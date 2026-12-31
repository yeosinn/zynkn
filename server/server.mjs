// ZynkN Sync Server — Zero-dependency encrypted blob sync (Node 22+).
// Stores opaque E2EE client blobs so the VPS never sees plaintext tabs/bookmarks/settings.
import http from 'node:http';
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const PORT = Number(process.env.SYNC_PORT || 18420);
const DATA_DIR = process.env.DATA_DIR || '/data';
const DB_PATH = path.join(DATA_DIR, 'zynkn-sync.json');
const MAX_BODY_BYTES = 5 * 1024 * 1024; // 5 MB max encrypted snapshot

fs.mkdirSync(DATA_DIR, { recursive: true });

function loadDb() {
  try {
    return JSON.parse(fs.readFileSync(DB_PATH, 'utf8'));
  } catch {
    return { users: {}, sessions: {} };
  }
}

function saveDb(db) {
  const tmp = `${DB_PATH}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(db, null, 2));
  fs.renameSync(tmp, DB_PATH);
}

let db = loadDb();

function hashPassword(password, salt) {
  return crypto.scryptSync(password, salt, 64).toString('hex');
}

function sendJson(res, status, payload) {
  const body = JSON.stringify(payload);
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Cache-Control': 'no-store',
    'X-Content-Type-Options': 'nosniff',
  });
  res.end(body);
}

function readJson(req) {
  return new Promise((resolve, reject) => {
    let size = 0;
    const chunks = [];
    req.on('data', (chunk) => {
      size += chunk.length;
      if (size > MAX_BODY_BYTES) {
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

function authUser(req) {
  const header = req.headers.authorization || '';
  const token = header.startsWith('Bearer ') ? header.slice(7).trim() : '';
  if (!token) return null;
  const hash = crypto.createHash('sha256').update(token).digest('hex');
  return db.sessions[hash] || null;
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || '/', `http://127.0.0.1:${PORT}`);
  const key = `${req.method} ${url.pathname}`;

  try {
    if (key === 'GET /health') {
      return sendJson(res, 200, { ok: true, service: 'zynkn-sync', version: '0.1.0' });
    }

    if (key === 'POST /v1/auth/register') {
      const { email, password } = await readJson(req);
      const id = String(email || '').trim().toLowerCase();
      if (!id || !id.includes('@') || typeof password !== 'string' || password.length < 8) {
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
        blob: null,
      };
      const token = crypto.randomBytes(32).toString('hex');
      db.sessions[crypto.createHash('sha256').update(token).digest('hex')] = id;
      saveDb(db);
      return sendJson(res, 201, { ok: true, email: id, token });
    }

    if (key === 'POST /v1/auth/login') {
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
      const token = crypto.randomBytes(32).toString('hex');
      db.sessions[crypto.createHash('sha256').update(token).digest('hex')] = id;
      saveDb(db);
      return sendJson(res, 200, { ok: true, email: id, token, revision: user.revision });
    }

    if (key === 'GET /v1/sync') {
      const userId = authUser(req);
      if (!userId || !db.users[userId]) return sendJson(res, 401, { error: 'unauthorized' });
      const u = db.users[userId];
      return sendJson(res, 200, {
        ok: true,
        revision: u.revision,
        updatedAt: u.updatedAt,
        blob: u.blob,
      });
    }

    if (key === 'PUT /v1/sync') {
      const userId = authUser(req);
      if (!userId || !db.users[userId]) return sendJson(res, 401, { error: 'unauthorized' });
      const { blob, baseRevision } = await readJson(req);
      const u = db.users[userId];
      if (typeof baseRevision === 'number' && baseRevision !== u.revision) {
        return sendJson(res, 409, { error: 'revision_conflict', revision: u.revision });
      }
      if (typeof blob !== 'string') {
        return sendJson(res, 400, { error: 'invalid_blob' });
      }
      u.blob = blob;
      u.revision += 1;
      u.updatedAt = new Date().toISOString();
      saveDb(db);
      return sendJson(res, 200, { ok: true, revision: u.revision, updatedAt: u.updatedAt });
    }

    sendJson(res, 404, { error: 'not_found' });
  } catch (err) {
    const code = err?.message === 'payload_too_large' ? 413 : 400;
    sendJson(res, code, { error: err?.message || 'bad_request' });
  }
});

server.listen(PORT, '0.0.0.0', () => {
  console.log(`[zynkn-sync] listening on port ${PORT}`);
});
