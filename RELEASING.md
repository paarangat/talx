# Releasing Talx

1. Set the version in `Cargo.toml`, run `cargo check` so that `Cargo.lock` follows, and set the same version in `package.json`.
2. Push a tag: `git tag v1.0.0 && git push origin v1.0.0`.
3. GitHub Actions builds one draft release. Install each build, walk through the checklists in `docs-dev/`, then publish the draft.
4. For 1.0 only: take the note that it is not released yet out of `README.md`.

It works without any secrets. These make it better:

| Name | Kind | What for |
|---|---|---|
| `MACOS_SELF_SIGNED_P12`, `MACOS_SELF_SIGNED_PASSWORD` | secrets | Keeps macOS permissions across updates |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | secrets | Signs updates |
| `TALX_UPDATER_PUBKEY` | variable | Lets the app check that signature. Without it the app only points to the download page |

## The macOS certificate, once

```bash
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -keyout key.pem -out cert.pem \
  -subj "/CN=Talx Self-Signed" \
  -addext "keyUsage=critical,digitalSignature" -addext "extendedKeyUsage=critical,codeSigning"
openssl pkcs12 -export -legacy -inkey key.pem -in cert.pem -out identity.p12
base64 < identity.p12 | tr -d '\n'
```

The last line is `MACOS_SELF_SIGNED_P12`. The password must not be empty. Keep `identity.p12` somewhere safe: with a new certificate everybody has to grant the permissions again.

## The update key, once

```bash
pnpm tauri signer generate -w talx.key
```

## What people see without paid signing

- **macOS** says it cannot verify the app. System Settings → Privacy & Security → *Open Anyway*.
- **Windows** says "Windows protected your PC". *More info* → *Run anyway*.
