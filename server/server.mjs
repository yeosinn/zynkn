// ZynkN Sync & Updates Server — Zero-dependency production-hardened server (Node 22+).
// Stores opaque E2EE client blobs so the VPS never sees plaintext tabs, bookmarks, or settings.
import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const MAX_BODY_BYTES = 5 * 1024 * 1024; // 5 MB max encrypted snapshot
const SESSION_TTL_MS = 30 * 24 * 60 * 60 * 1000; // 30 days
const AUTH_RATE_WINDOW_MS = 60 * 1000; // 1 min
const AUTH_RATE_MAX = 15; // attempts per IP per window

export function createSyncServer(options = {}) {
  const dataDir = options.dataDir || process.env.DATA_DIR || '/data';
  const updatesDir = options.updatesDir || process.env.UPDATES_DIR || path.join(dataDir, 'updates');
  const dbPath = path.join(dataDir, 'zynkn-sync.json');
  const allowedOrigin = options.allowedOrigin ?? process.env.ALLOWED_ORIGIN ?? '';
  const maxBodyBytes = options.maxBodyBytes ?? MAX_BODY_BYTES;
  const authRateMax = options.authRateMax ?? AUTH_RATE_MAX;
  const authRateWindowMs = options.authRateWindowMs ?? AUTH_RATE_WINDOW_MS;

  fs.mkdirSync(dataDir, { recursive: true });
  fs.mkdirSync(updatesDir, { recursive: true });

  function loadDb() {
    try {
      const parsed = JSON.parse(fs.readFileSync(dbPath, 'utf8'));
      return {
        users: parsed.users && typeof parsed.users === 'object' ? parsed.users : {},
        sessions: parsed.sessions && typeof parsed.sessions === 'object' ? parsed.sessions : {},
      };
    } catch {
      return { users: {}, sessions: {} };
    }
  }

  let db = loadDb();
  const rateBuckets = new Map();

  function saveDb() {
    const tmp = `${dbPath}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify(db, null, 2), { mode: 0o600 });
    fs.renameSync(tmp, dbPath);
  }

  function pruneSessions(now = Date.now()) {
    let changed = false;
    for (const [hash, entry] of Object.entries(db.sessions)) {
      const expiresAt = typeof entry === 'object' && entry ? entry.expiresAt : 0;
      if (expiresAt && expiresAt < now) {
        delete db.sessions[hash];
        changed = true;
      }
    }
    if (changed) saveDb();
  }

  function hashToken(token) {
    return crypto.createHash('sha256').update(token).digest('hex');
  }

  function hashPassword(password, salt) {
    return crypto.scryptSync(password, salt, 64).toString('hex');
  }

  function isRateLimited(ip) {
    const now = Date.now();
    const bucket = rateBuckets.get(ip);
    if (!bucket || now - bucket.start > authRateWindowMs) {
      rateBuckets.set(ip, { start: now, count: 1 });
      return false;
    }
    bucket.count += 1;
    return bucket.count > authRateMax;
  }

  function clientIp(req) {
    const fwd = req.headers['cf-connecting-ip'] || req.headers['x-forwarded-for'];
    if (typeof fwd === 'string' && fwd.trim()) {
      return fwd.split(',')[0].trim();
    }
    return req.socket.remoteAddress || 'unknown';
  }

  function securityHeaders(extra = {}) {
    const headers = {
      'Content-Type': 'application/json; charset=utf-8',
      'Cache-Control': 'no-store',
      'X-Content-Type-Options': 'nosniff',
      'X-Frame-Options': 'DENY',
      'Referrer-Policy': 'no-referrer',
      ...extra,
    };
    if (allowedOrigin) {
      headers['Access-Control-Allow-Origin'] = allowedOrigin;
      headers['Access-Control-Allow-Headers'] = 'Authorization, Content-Type';
      headers['Access-Control-Allow-Methods'] = 'GET, POST, PUT, DELETE, OPTIONS';
    }
    return headers;
  }

  function sendJson(res, status, payload) {
    res.writeHead(status, securityHeaders());
    res.end(JSON.stringify(payload));
  }

  function readJson(req) {
    return new Promise((resolve, reject) => {
      let size = 0;
      const chunks = [];
      req.on('data', (chunk) => {
        size += chunk.length;
        if (size > maxBodyBytes) {
          req.destroy();
          reject(new Error('payload_too_large'));
          return;
        }
        chunks.push(chunk);
      });
      req.on('end', () => {
        try {
          resolve(JSON.parse(Buffer.concat(chunks).toString('utf8') || '{}'));
        } catch {
          reject(new Error('invalid_json'));
        }
      });
      req.on('error', reject);
    });
  }

  function authSession(req) {
    const header = req.headers.authorization || '';
    const token = header.startsWith('Bearer ') ? header.slice(7).trim() : '';
    if (!token) return null;
    const tokenHash = hashToken(token);
    const entry = db.sessions[tokenHash];
    if (!entry) return null;
    // Support legacy string session entries seamlessly
    if (typeof entry === 'string') {
      return { tokenHash, userId: entry };
    }
    if (!entry.userId || (entry.expiresAt && entry.expiresAt < Date.now())) {
      delete db.sessions[tokenHash];
      saveDb();
      return null;
    }
    return { tokenHash, userId: entry.userId };
  }

  function issueSession(userId) {
    pruneSessions();
    const token = crypto.randomBytes(32).toString('hex');
    const tokenHash = hashToken(token);
    db.sessions[tokenHash] = {
      userId,
      createdAt: new Date().toISOString(),
      expiresAt: Date.now() + SESSION_TTL_MS,
    };
    return token;
  }

  function loadLatestManifest() {
    const manifestPath = path.join(updatesDir, 'latest.json');
    try {
      const raw = fs.readFileSync(manifestPath, 'utf8');
      const parsed = JSON.parse(raw);
      return parsed && typeof parsed === 'object' ? parsed : null;
    } catch {
      return null;
    }
  }

  const server = http.createServer(async (req, res) => {
    const url = new URL(req.url || '/', 'http://127.0.0.1');
    const key = `${req.method} ${url.pathname}`;

    if (req.method === 'OPTIONS') {
      res.writeHead(204, securityHeaders());
      return res.end();
    }

    try {
      if (key === 'GET /health') {
        return sendJson(res, 200, {
          ok: true,
          service: 'zynkn-sync',
          version: '0.1.0',
          users: Object.keys(db.users).length,
          uptimeSec: Math.round(process.uptime()),
        });
      }

      if (key === 'GET /v1/updates/latest.json') {
        const manifest = loadLatestManifest();
        if (!manifest) {
          return sendJson(res, 200, {
            ok: true,
            version: '0.1.0',
            channel: 'stable',
            notes: 'No hay nuevas publicaciones cargadas todavía en el servidor.',
            url: null,
            sha256: null,
          });
        }
        return sendJson(res, 200, { ok: true, ...manifest });
      }

      if (key === 'POST /v1/auth/register') {
        if (isRateLimited(clientIp(req))) {
          return sendJson(res, 429, { error: 'rate_limited' });
        }
        const { email, password } = await readJson(req);
        const id = String(email || '').trim().toLowerCase();
        if (!id || !id.includes('@') || id.length > 254 || typeof password !== 'string' || password.length < 8) {
          return sendJson(res, 400, { error: 'invalid_credentials' });
        }
        if (db.users[id]) {
          return sendJson(res, 409, { error: 'user_exists' });
        }
        const salt = crypto.randomBytes(16).toString('hex');
        db.users[id] = {
          salt,
          passHash: hashPassword(password, salt),
          createdAt: new Date().toISOString(),
          revision: 0,
          updatedAt: null,
          sha256: null,
          blob: null,
        };
        const token = issueSession(id);
        saveDb();
        return sendJson(res, 201, { ok: true, email: id, token, revision: 0 });
      }

      if (key === 'POST /v1/auth/login') {
        if (isRateLimited(clientIp(req))) {
          return sendJson(res, 429, { error: 'rate_limited' });
        }
        const { email, password } = await readJson(req);
        const id = String(email || '').trim().toLowerCase();
        const user = db.users[id];
        if (!user || typeof password !== 'string') {
          return sendJson(res, 401, { error: 'invalid_credentials' });
        }
        const attempt = Buffer.from(hashPassword(password, user.salt), 'hex');
        const expected = Buffer.from(user.passHash, 'hex');
        if (attempt.length !== expected.length || !crypto.timingSafeEqual(attempt, expected)) {
          return sendJson(res, 401, { error: 'invalid_credentials' });
        }
        const token = issueSession(id);
        saveDb();
        return sendJson(res, 200, { ok: true, email: id, token, revision: user.revision });
      }

      if (key === 'POST /v1/auth/logout') {
        const sess = authSession(req);
        if (!sess) return sendJson(res, 401, { error: 'unauthorized' });
        delete db.sessions[sess.tokenHash];
        saveDb();
        return sendJson(res, 200, { ok: true });
      }

      if (key === 'GET /v1/auth/me') {
        const sess = authSession(req);
        if (!sess || !db.users[sess.userId]) return sendJson(res, 401, { error: 'unauthorized' });
        const u = db.users[sess.userId];
        return sendJson(res, 200, {
          ok: true,
          email: sess.userId,
          createdAt: u.createdAt,
          revision: u.revision,
          updatedAt: u.updatedAt,
          sha256: u.sha256 || null,
        });
      }

      if (key === 'DELETE /v1/account') {
        const sess = authSession(req);
        if (!sess || !db.users[sess.userId]) return sendJson(res, 401, { error: 'unauthorized' });
        delete db.users[sess.userId];
        for (const [hash, entry] of Object.entries(db.sessions)) {
          const owner = typeof entry === 'string' ? entry : entry?.userId;
          if (owner === sess.userId) delete db.sessions[hash];
        }
        saveDb();
        return sendJson(res, 200, { ok: true });
      }

      if (key === 'GET /v1/sync') {
        const sess = authSession(req);
        if (!sess || !db.users[sess.userId]) return sendJson(res, 401, { error: 'unauthorized' });
        const u = db.users[sess.userId];
        return sendJson(res, 200, {
          ok: true,
          revision: u.revision,
          updatedAt: u.updatedAt,
          sha256: u.sha256 || null,
          blob: u.blob,
        });
      }

      if (key === 'PUT /v1/sync') {
        const sess = authSession(req);
        if (!sess || !db.users[sess.userId]) return sendJson(res, 401, { error: 'unauthorized' });
        const { blob, baseRevision } = await readJson(req);
        const u = db.users[sess.userId];
        if (typeof baseRevision === 'number' && baseRevision !== u.revision) {
          return sendJson(res, 409, { error: 'revision_conflict', revision: u.revision });
        }
        if (typeof blob !== 'string' || blob.length === 0) {
          return sendJson(res, 400, { error: 'invalid_blob' });
        }
        const sha256 = crypto.createHash('sha256').update(blob, 'utf8').digest('hex');
        u.blob = blob;
        u.sha256 = sha256;
        u.revision += 1;
        u.updatedAt = new Date().toISOString();
        saveDb();
        return sendJson(res, 200, {
          ok: true,
          revision: u.revision,
          updatedAt: u.updatedAt,
          sha256,
        });
      }

      sendJson(res, 404, { error: 'not_found' });
    } catch (err) {
      const code = err?.message === 'payload_too_large' ? 413 : 400;
      sendJson(res, code, { error: err?.message || 'bad_request' });
    }
  });

  return server;
}

const isMain = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  const PORT = Number(process.env.SYNC_PORT || 18420);
  const server = createSyncServer();
  server.listen(PORT, '0.0.0.0', () => {
    console.log(`[zynkn-sync] listening on port ${PORT}`);
  });
  const shutdown = (sig) => {
    console.log(`[zynkn-sync] received ${sig}, closing...`);
    server.close(() => process.exit(0));
    setTimeout(() => process.exit(0), 3000).unref();
  };
  process.on('SIGINT', () => shutdown('SIGINT'));
  process.on('SIGTERM', () => shutdown('SIGTERM'));
}
