# Privacy Policy

*Last updated: January 1, 2027*

**ZynkN** is an open-source, local-first desktop web browser (`MIT OR Apache-2.0`). This policy explains what data ZynkN handles locally, what optional online features exist, and how your data is protected.

## 1. Zero Telemetry

ZynkN does **not** collect usage analytics, crash telemetry, advertising identifiers, browsing history telemetry, or behavioral profiles. We do not sell, rent, or share personal data with third parties.

## 2. Data Stored Locally on Your Device

Unless you explicitly enable optional sync, all browser data stays strictly on your computer inside your local profile folder (`.zynkn-profile`):

- **Browsing data**: bookmarks, history, open tabs/workspaces, downloads metadata, custom themes, extensions/userscripts, and per-site permissions.
- **Local password vault (`vault.dpapi`)**: encrypted on disk using **Windows DPAPI (`CryptProtectData`)**, tied to your OS user account.
- **AI provider keys (`ai_keys.dpapi`)**: encrypted with **Windows DPAPI** if you configure an optional BYOK provider.
- **InPrivate / Incognito workspaces**: excluded from session persistence, browsing history, undo stack, and the AI Sidecar.

## 3. Optional Account Hub Sync (`n.zynkapp.es`)

ZynkN works **100% without an account**. If you voluntarily register or sign in to **ZynkN Cloud (Account Hub)** at `https://n.zynkapp.es`:

- The sync backend receives your **email address**, a password hashed with **Argon2id** (never stored in plain text), and the **workspaces, tabs, and bookmarks** you choose to synchronize.
- Session tokens (256-bit random values) are stored server-side only as **SHA-256 hashes** with a 30-day expiration.
- All traffic is transmitted over **HTTPS**.
- You may sign out at any time from the browser to stop synchronization, and request deletion of your account data via [GitHub Issues](https://github.com/yeosinn/zynkn/issues) or a private advisory described in [SECURITY.md](SECURITY.md).

## 4. Network Requests Triggered by Features

- **Web browsing (WebView2 / CEF)**: when you visit websites, those sites receive standard network requests governed by their own privacy policies. ZynkN provides built-in tracker blocking, third-party cookie blocking, Force HTTPS, and optional DNS over HTTPS (DoH) / Proxy configuration.
- **Updates & Extension Catalog**: in the Microsoft Store (MSIX) edition, updates are delivered automatically by Microsoft Store (in-app `.exe` downloading is disabled). In standalone GitHub Releases builds, ZynkN checks `https://n.zynkapp.es/v1/updates/latest.json` (with fallback to GitHub Releases `latest.json`) over HTTPS and verifies installers against **SHA-256** checksums before execution.
- **On-demand Translation**: page content is sent to Google Translate (`https://translate.google.com/translate`) only when you trigger translation or enable auto-translation for a domain.
- **Optional AI Sidecar**: idle/disabled by default. Prompts and page context are sent **only** when you explicitly invoke the AI Sidecar with your chosen provider (local **Ollama**, or your own API key for **Gemini**, **OpenAI**, **Anthropic**, or an OpenAI-compatible endpoint). It is blocked in Incognito workspaces.
- **WebView2 runtime dependency**: ZynkN uses Microsoft Edge WebView2 Runtime shipped with Windows 10/11 (or available directly from Microsoft if missing).

## 5. Distribution & Integrity

- **Microsoft Store edition (MSIX)**: automatically signed and updated by Microsoft Store.
- **Standalone GitHub Releases builds**: accompanied by `SHA256SUMS.txt` so users can verify file integrity before installing. Standalone builds are currently unsigned while the open-source project grows.

## 6. Security & Contact

To report a security or privacy vulnerability privately, please follow [SECURITY.md](SECURITY.md) (GitHub **Security → Advisories → Report a vulnerability**). For general privacy questions or account data deletion requests, open an issue at [github.com/yeosinn/zynkn/issues](https://github.com/yeosinn/zynkn/issues).
