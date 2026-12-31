import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createSyncServer } from './server.mjs';

function startTempServer(opts = {}) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'zynkn-sync-test-'));
  const updatesDir = path.join(dir, 'updates');
  const server = createSyncServer({ dataDir: dir, updatesDir, ...opts });
  return new Promise((resolve) => {
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      resolve({
        base: `http://127.0.0.1:${port}`,
        dir,
        updatesDir,
        close: () =>
          new Promise((res) => {
            server.close(() => {
              fs.rmSync(dir, { recursive: true, force: true });
              res();
            });
          }),
      });
    });
  });
}

test('health and updates endpoints work', async () => {
  const ctx = await startTempServer();
  try {
    const h = await fetch(`${ctx.base}/health`);
    assert.equal(h.status, 200);
    const hJson = await h.json();
    assert.equal(hJson.ok, true);
    assert.equal(hJson.service, 'zynkn-sync');
    assert.equal(h.headers.get('x-content-type-options'), 'nosniff');

    const u1 = await fetch(`${ctx.base}/v1/updates/latest.json`);
    assert.equal(u1.status, 200);
    assert.equal((await u1.json()).version, '0.1.0');

    fs.writeFileSync(
      path.join(ctx.updatesDir, 'latest.json'),
      JSON.stringify({ version: '0.2.0', channel: 'stable', url: 'https://example.com/setup.exe' }),
    );
    const u2 = await fetch(`${ctx.base}/v1/updates/latest.json`);
    assert.equal((await u2.json()).version, '0.2.0');
  } finally {
    await ctx.close();
  }
});

test('register, login, sync optimistic locking, logout, and delete account', async () => {
  const ctx = await startTempServer();
  try {
    const reg = await fetch(`${ctx.base}/v1/auth/register`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: 'user@zynkn.test', password: 'strong-password-123' }),
    });
    assert.equal(reg.status, 201);
    const { token } = await reg.json();
    assert.ok(token);

    const dup = await fetch(`${ctx.base}/v1/auth/register`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: 'user@zynkn.test', password: 'strong-password-123' }),
    });
    assert.equal(dup.status, 409);

    const put1 = await fetch(`${ctx.base}/v1/sync`, {
      method: 'PUT',
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ blob: 'ciphertext-v1', baseRevision: 0 }),
    });
    assert.equal(put1.status, 200);
    const p1 = await put1.json();
    assert.equal(p1.revision, 1);
    assert.equal(typeof p1.sha256, 'string');

    const conflict = await fetch(`${ctx.base}/v1/sync`, {
      method: 'PUT',
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ blob: 'stale-write', baseRevision: 0 }),
    });
    assert.equal(conflict.status, 409);

    const get1 = await fetch(`${ctx.base}/v1/sync`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    assert.equal(get1.status, 200);
    const g1 = await get1.json();
    assert.equal(g1.blob, 'ciphertext-v1');
    assert.equal(g1.sha256, p1.sha256);

    const me = await fetch(`${ctx.base}/v1/auth/me`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    assert.equal(me.status, 200);
    assert.equal((await me.json()).email, 'user@zynkn.test');

    const out = await fetch(`${ctx.base}/v1/auth/logout`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${token}` },
    });
    assert.equal(out.status, 200);

    const afterOut = await fetch(`${ctx.base}/v1/auth/me`, {
      headers: { Authorization: `Bearer ${token}` },
    });
    assert.equal(afterOut.status, 401);

    const login = await fetch(`${ctx.base}/v1/auth/login`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: 'user@zynkn.test', password: 'strong-password-123' }),
    });
    assert.equal(login.status, 200);
    const lJson = await login.json();

    const del = await fetch(`${ctx.base}/v1/account`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${lJson.token}` },
    });
    assert.equal(del.status, 200);

    const gone = await fetch(`${ctx.base}/v1/auth/me`, {
      headers: { Authorization: `Bearer ${lJson.token}` },
    });
    assert.equal(gone.status, 401);
  } finally {
    await ctx.close();
  }
});

test('auth rate limiting protects against brute force', async () => {
  const ctx = await startTempServer({ authRateMax: 3, authRateWindowMs: 60_000 });
  try {
    for (let i = 0; i < 3; i += 1) {
      const r = await fetch(`${ctx.base}/v1/auth/login`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ email: 'nobody@test.dev', password: 'wrongpassword' }),
      });
      assert.equal(r.status, 401);
    }
    const blocked = await fetch(`${ctx.base}/v1/auth/login`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: 'nobody@test.dev', password: 'wrongpassword' }),
    });
    assert.equal(blocked.status, 429);
  } finally {
    await ctx.close();
  }
});
