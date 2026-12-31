use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::RwLock;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub id: i64,
    pub email: String,
    pub created_at: DateTime<Utc>,
    pub revision: i64,
    pub blob_updated_at: Option<DateTime<Utc>>,
    pub blob_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSnapshot {
    pub revision: i64,
    pub updated_at: Option<DateTime<Utc>>,
    pub sha256: Option<String>,
    pub blob: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSession {
    pub device_name: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub last_seen: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtensionEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub description: String,
    pub matches: Vec<String>,
    pub download_url: Option<String>,
    pub sha256: Option<String>,
    pub verified: bool,
}

#[derive(Debug)]
pub enum StoreError {
    Conflict(i64),
    DuplicateEmail,
    Unauthorized,
    NotFound,
    Internal(String),
}

pub trait SyncStore: Send + Sync {
    fn ping(&self) -> BoxFuture<'_, Result<u64, StoreError>>;
    fn register_user(
        &self,
        email: String,
        password_hash: String,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<UserProfile, StoreError>>;
    fn find_user_auth(&self, email: String) -> BoxFuture<'_, Result<(i64, String, i64), StoreError>>;
    fn create_session(
        &self,
        user_id: i64,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<(), StoreError>>;
    fn authenticate(&self, token_hash: String) -> BoxFuture<'_, Result<UserProfile, StoreError>>;
    fn revoke_session(&self, token_hash: String) -> BoxFuture<'_, Result<(), StoreError>>;
    fn list_sessions(&self, user_id: i64) -> BoxFuture<'_, Result<Vec<DeviceSession>, StoreError>>;
    fn delete_account(&self, user_id: i64) -> BoxFuture<'_, Result<(), StoreError>>;
    fn get_sync(&self, user_id: i64) -> BoxFuture<'_, Result<SyncSnapshot, StoreError>>;
    fn put_sync(
        &self,
        user_id: i64,
        blob: String,
        sha256: String,
        base_revision: Option<i64>,
    ) -> BoxFuture<'_, Result<(i64, DateTime<Utc>, String), StoreError>>;
    fn list_extensions(&self) -> BoxFuture<'_, Result<Vec<ExtensionEntry>, StoreError>>;
    fn record_audit(
        &self,
        user_id: Option<i64>,
        event_type: &'static str,
        ip: Option<String>,
    ) -> BoxFuture<'_, ()>;
}

// ---------------------------------------------------------------------------
// Production store: PostgreSQL 17 via sqlx
// ---------------------------------------------------------------------------

pub struct PostgresStore {
    pool: sqlx::PgPool,
}

impl PostgresStore {
    pub async fn connect_and_migrate(database_url: &str) -> anyhow::Result<Self> {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(12)
            .acquire_timeout(std::time::Duration::from_secs(5))
            .connect(database_url)
            .await?;

        let schema = include_str!("../migrations/0001_init.sql");
        for stmt in schema.split(';') {
            let trimmed = stmt.trim();
            if !trimmed.is_empty() {
                sqlx::query(trimmed).execute(&pool).await?;
            }
        }

        // Seed curated first-party extension catalog entries idempotently
        let defaults = default_extensions();
        for ext in defaults {
            let matches_json = serde_json::to_value(&ext.matches).unwrap_or_default();
            sqlx::query(
                "INSERT INTO extensions_registry (id, name, version, author, description, matches_json, verified)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (id) DO NOTHING",
            )
            .bind(&ext.id)
            .bind(&ext.name)
            .bind(&ext.version)
            .bind(&ext.author)
            .bind(&ext.description)
            .bind(matches_json)
            .bind(ext.verified)
            .execute(&pool)
            .await?;
        }

        Ok(Self { pool })
    }
}

impl SyncStore for PostgresStore {
    fn ping(&self) -> BoxFuture<'_, Result<u64, StoreError>> {
        Box::pin(async move {
            let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
                .fetch_one(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;
            Ok(count.0.max(0) as u64)
        })
    }

    fn register_user(
        &self,
        email: String,
        password_hash: String,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<UserProfile, StoreError>> {
        Box::pin(async move {
            let mut tx = self
                .pool
                .begin()
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            let row: (i64, String, DateTime<Utc>, i64) = match sqlx::query_as(
                "INSERT INTO users (email, password_hash) VALUES ($1, $2)
                 RETURNING id, email, created_at, revision",
            )
            .bind(&email)
            .bind(&password_hash)
            .fetch_one(&mut *tx)
            .await
            {
                Ok(r) => r,
                Err(sqlx::Error::Database(db_err)) if db_err.code().as_deref() == Some("23505") => {
                    return Err(StoreError::DuplicateEmail);
                }
                Err(e) => return Err(StoreError::Internal(e.to_string())),
            };

            sqlx::query(
                "INSERT INTO sessions (token_hash, user_id, device_name, expires_at)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(&token_hash)
            .bind(row.0)
            .bind(&device_name)
            .bind(expires_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?;

            tx.commit()
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            Ok(UserProfile {
                id: row.0,
                email: row.1,
                created_at: row.2,
                revision: row.3,
                blob_updated_at: None,
                blob_sha256: None,
            })
        })
    }

    fn find_user_auth(&self, email: String) -> BoxFuture<'_, Result<(i64, String, i64), StoreError>> {
        Box::pin(async move {
            sqlx::query_as("SELECT id, password_hash, revision FROM users WHERE email = $1")
                .bind(&email)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?
                .ok_or(StoreError::Unauthorized)
        })
    }

    fn create_session(
        &self,
        user_id: i64,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM sessions WHERE expires_at < NOW()")
                .execute(&self.pool)
                .await
                .ok();
            sqlx::query(
                "INSERT INTO sessions (token_hash, user_id, device_name, expires_at)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(&token_hash)
            .bind(user_id)
            .bind(&device_name)
            .bind(expires_at)
            .execute(&self.pool)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?;
            Ok(())
        })
    }

    fn authenticate(&self, token_hash: String) -> BoxFuture<'_, Result<UserProfile, StoreError>> {
        Box::pin(async move {
            let row: Option<(i64, String, DateTime<Utc>, i64, Option<DateTime<Utc>>, Option<String>)> =
                sqlx::query_as(
                    "SELECT u.id, u.email, u.created_at, u.revision, u.blob_updated_at, u.blob_sha256
                     FROM sessions s
                     JOIN users u ON u.id = s.user_id
                     WHERE s.token_hash = $1 AND s.expires_at > NOW()",
                )
                .bind(&token_hash)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            let Some(r) = row else {
                return Err(StoreError::Unauthorized);
            };
            sqlx::query("UPDATE sessions SET last_seen = NOW() WHERE token_hash = $1")
                .bind(&token_hash)
                .execute(&self.pool)
                .await
                .ok();

            Ok(UserProfile {
                id: r.0,
                email: r.1,
                created_at: r.2,
                revision: r.3,
                blob_updated_at: r.4,
                blob_sha256: r.5,
            })
        })
    }

    fn revoke_session(&self, token_hash: String) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            let res = sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
                .bind(&token_hash)
                .execute(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;
            if res.rows_affected() == 0 {
                return Err(StoreError::Unauthorized);
            }
            Ok(())
        })
    }

    fn list_sessions(&self, user_id: i64) -> BoxFuture<'_, Result<Vec<DeviceSession>, StoreError>> {
        Box::pin(async move {
            let rows: Vec<(String, DateTime<Utc>, DateTime<Utc>, DateTime<Utc>)> = sqlx::query_as(
                "SELECT device_name, created_at, expires_at, last_seen
                 FROM sessions WHERE user_id = $1 AND expires_at > NOW()
                 ORDER BY last_seen DESC",
            )
            .bind(user_id)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?;

            Ok(rows
                .into_iter()
                .map(|(device_name, created_at, expires_at, last_seen)| DeviceSession {
                    device_name,
                    created_at,
                    expires_at,
                    last_seen,
                })
                .collect())
        })
    }

    fn delete_account(&self, user_id: i64) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            sqlx::query("DELETE FROM users WHERE id = $1")
                .bind(user_id)
                .execute(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;
            Ok(())
        })
    }

    fn get_sync(&self, user_id: i64) -> BoxFuture<'_, Result<SyncSnapshot, StoreError>> {
        Box::pin(async move {
            let row: (i64, Option<DateTime<Utc>>, Option<String>, Option<String>) = sqlx::query_as(
                "SELECT revision, blob_updated_at, blob_sha256, blob FROM users WHERE id = $1",
            )
            .bind(user_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?
            .ok_or(StoreError::NotFound)?;

            Ok(SyncSnapshot {
                revision: row.0,
                updated_at: row.1,
                sha256: row.2,
                blob: row.3,
            })
        })
    }

    fn put_sync(
        &self,
        user_id: i64,
        blob: String,
        sha256: String,
        base_revision: Option<i64>,
    ) -> BoxFuture<'_, Result<(i64, DateTime<Utc>, String), StoreError>> {
        Box::pin(async move {
            let mut tx = self
                .pool
                .begin()
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            let (cur_rev,): (i64,) =
                sqlx::query_as("SELECT revision FROM users WHERE id = $1 FOR UPDATE")
                    .bind(user_id)
                    .fetch_optional(&mut *tx)
                    .await
                    .map_err(|e| StoreError::Internal(e.to_string()))?
                    .ok_or(StoreError::NotFound)?;

            if let Some(expected) = base_revision {
                if expected != cur_rev {
                    return Err(StoreError::Conflict(cur_rev));
                }
            }

            let next_rev = cur_rev + 1;
            let now = Utc::now();
            let size_bytes = blob.len() as i64;

            sqlx::query(
                "UPDATE users SET revision = $1, blob = $2, blob_sha256 = $3, blob_updated_at = $4
                 WHERE id = $5",
            )
            .bind(next_rev)
            .bind(&blob)
            .bind(&sha256)
            .bind(now)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?;

            sqlx::query(
                "INSERT INTO sync_revisions (user_id, revision, blob_sha256, size_bytes)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(user_id)
            .bind(next_rev)
            .bind(&sha256)
            .bind(size_bytes)
            .execute(&mut *tx)
            .await
            .map_err(|e| StoreError::Internal(e.to_string()))?;

            tx.commit()
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            Ok((next_rev, now, sha256))
        })
    }

    fn list_extensions(&self) -> BoxFuture<'_, Result<Vec<ExtensionEntry>, StoreError>> {
        Box::pin(async move {
            let rows: Vec<(String, String, String, String, String, serde_json::Value, Option<String>, Option<String>, bool)> =
                sqlx::query_as(
                    "SELECT id, name, version, author, description, matches_json, download_url, sha256, verified
                     FROM extensions_registry ORDER BY verified DESC, name ASC",
                )
                .fetch_all(&self.pool)
                .await
                .map_err(|e| StoreError::Internal(e.to_string()))?;

            Ok(rows
                .into_iter()
                .map(|r| ExtensionEntry {
                    id: r.0,
                    name: r.1,
                    version: r.2,
                    author: r.3,
                    description: r.4,
                    matches: serde_json::from_value(r.5).unwrap_or_default(),
                    download_url: r.6,
                    sha256: r.7,
                    verified: r.8,
                })
                .collect())
        })
    }

    fn record_audit(
        &self,
        user_id: Option<i64>,
        event_type: &'static str,
        ip: Option<String>,
    ) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            sqlx::query(
                "INSERT INTO audit_events (user_id, event_type, ip_addr) VALUES ($1, $2, $3)",
            )
            .bind(user_id)
            .bind(event_type)
            .bind(ip)
            .execute(&self.pool)
            .await
            .ok();
        })
    }
}

pub fn default_extensions() -> Vec<ExtensionEntry> {
    vec![
        ExtensionEntry {
            id: "youtube-zen".into(),
            name: "YouTube Zen".into(),
            version: "1.0.0".into(),
            author: "ZynkN".into(),
            description: "Oculta Shorts y distracciones innecesarias para ver vídeos tranquilo.".into(),
            matches: vec!["*://*.youtube.com/*".into()],
            download_url: None,
            sha256: None,
            verified: true,
        },
        ExtensionEntry {
            id: "video-speed".into(),
            name: "Velocidad de Vídeo".into(),
            version: "2.0.0".into(),
            author: "ZynkN".into(),
            description: "Control preciso (0.25× a 4×) y saltos rápidos para cualquier vídeo HTML5.".into(),
            matches: vec!["<all_urls>".into()],
            download_url: None,
            sha256: None,
            verified: true,
        },
        ExtensionEntry {
            id: "audio-boost".into(),
            name: "Audio Booster 200%".into(),
            version: "2.0.0".into(),
            author: "ZynkN".into(),
            description: "Amplifica sonido bajo hasta un 250 % con Web Audio API y botón Mute.".into(),
            matches: vec!["<all_urls>".into()],
            download_url: None,
            sha256: None,
            verified: true,
        },
    ]
}

// ---------------------------------------------------------------------------
// In-memory store (used strictly by automated router unit tests)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MemData {
    next_id: i64,
    users: HashMap<i64, (UserProfile, String, Option<String>)>,
    emails: HashMap<String, i64>,
    sessions: HashMap<String, (i64, DeviceSession)>,
}

#[derive(Clone, Default)]
pub struct MemoryStore {
    inner: Arc<RwLock<MemData>>,
}

impl SyncStore for MemoryStore {
    fn ping(&self) -> BoxFuture<'_, Result<u64, StoreError>> {
        Box::pin(async move { Ok(self.inner.read().await.users.len() as u64) })
    }

    fn register_user(
        &self,
        email: String,
        password_hash: String,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<UserProfile, StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            if db.emails.contains_key(&email) {
                return Err(StoreError::DuplicateEmail);
            }
            db.next_id += 1;
            let id = db.next_id;
            let now = Utc::now();
            let profile = UserProfile {
                id,
                email: email.clone(),
                created_at: now,
                revision: 0,
                blob_updated_at: None,
                blob_sha256: None,
            };
            db.emails.insert(email, id);
            db.users.insert(id, (profile.clone(), password_hash, None));
            db.sessions.insert(
                token_hash,
                (
                    id,
                    DeviceSession {
                        device_name,
                        created_at: now,
                        expires_at,
                        last_seen: now,
                    },
                ),
            );
            Ok(profile)
        })
    }

    fn find_user_auth(&self, email: String) -> BoxFuture<'_, Result<(i64, String, i64), StoreError>> {
        Box::pin(async move {
            let db = self.inner.read().await;
            let &id = db.emails.get(&email).ok_or(StoreError::Unauthorized)?;
            let (profile, hash, _) = db.users.get(&id).ok_or(StoreError::Unauthorized)?;
            Ok((id, hash.clone(), profile.revision))
        })
    }

    fn create_session(
        &self,
        user_id: i64,
        token_hash: String,
        device_name: String,
        expires_at: DateTime<Utc>,
    ) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            let now = Utc::now();
            db.sessions.insert(
                token_hash,
                (
                    user_id,
                    DeviceSession {
                        device_name,
                        created_at: now,
                        expires_at,
                        last_seen: now,
                    },
                ),
            );
            Ok(())
        })
    }

    fn authenticate(&self, token_hash: String) -> BoxFuture<'_, Result<UserProfile, StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            let user_id = {
                let Some((uid, sess)) = db.sessions.get_mut(&token_hash) else {
                    return Err(StoreError::Unauthorized);
                };
                if sess.expires_at <= Utc::now() {
                    return Err(StoreError::Unauthorized);
                }
                sess.last_seen = Utc::now();
                *uid
            };
            db.users
                .get(&user_id)
                .map(|(p, _, _)| p.clone())
                .ok_or(StoreError::Unauthorized)
        })
    }

    fn revoke_session(&self, token_hash: String) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            if db.sessions.remove(&token_hash).is_none() {
                return Err(StoreError::Unauthorized);
            }
            Ok(())
        })
    }

    fn list_sessions(&self, user_id: i64) -> BoxFuture<'_, Result<Vec<DeviceSession>, StoreError>> {
        Box::pin(async move {
            let db = self.inner.read().await;
            Ok(db
                .sessions
                .values()
                .filter(|(uid, s)| *uid == user_id && s.expires_at > Utc::now())
                .map(|(_, s)| s.clone())
                .collect())
        })
    }

    fn delete_account(&self, user_id: i64) -> BoxFuture<'_, Result<(), StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            if let Some((profile, _, _)) = db.users.remove(&user_id) {
                db.emails.remove(&profile.email);
            }
            db.sessions.retain(|_, (uid, _)| *uid != user_id);
            Ok(())
        })
    }

    fn get_sync(&self, user_id: i64) -> BoxFuture<'_, Result<SyncSnapshot, StoreError>> {
        Box::pin(async move {
            let db = self.inner.read().await;
            let (profile, _, blob) = db.users.get(&user_id).ok_or(StoreError::NotFound)?;
            Ok(SyncSnapshot {
                revision: profile.revision,
                updated_at: profile.blob_updated_at,
                sha256: profile.blob_sha256.clone(),
                blob: blob.clone(),
            })
        })
    }

    fn put_sync(
        &self,
        user_id: i64,
        blob: String,
        sha256: String,
        base_revision: Option<i64>,
    ) -> BoxFuture<'_, Result<(i64, DateTime<Utc>, String), StoreError>> {
        Box::pin(async move {
            let mut db = self.inner.write().await;
            let (profile, _, slot) = db.users.get_mut(&user_id).ok_or(StoreError::NotFound)?;
            if let Some(expected) = base_revision {
                if expected != profile.revision {
                    return Err(StoreError::Conflict(profile.revision));
                }
            }
            profile.revision += 1;
            let now = Utc::now();
            profile.blob_updated_at = Some(now);
            profile.blob_sha256 = Some(sha256.clone());
            *slot = Some(blob);
            Ok((profile.revision, now, sha256))
        })
    }

    fn list_extensions(&self) -> BoxFuture<'_, Result<Vec<ExtensionEntry>, StoreError>> {
        Box::pin(async move { Ok(default_extensions()) })
    }

    fn record_audit(
        &self,
        _user_id: Option<i64>,
        _event_type: &'static str,
        _ip: Option<String>,
    ) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}
