# Setting Up Signed Auto-Update Keys (GitHub Secrets)

SPS Forge uses an **Ed25519** keypair to sign releases so clients can verify updates before installing them. Generate the keypair **locally on your own computer**—never generate or share your private key inside chat or commit it to Git.

## 1. Install the Python dependency

In your terminal (Git Bash, PowerShell, macOS Terminal, or Linux shell):

```bash
pip install cryptography
```

## 2. Generate the keypair

From the root of your SPS Forge repository, run:

```bash
python tools/gen_update_key.py
```

This creates a local `sps_forge_keys/` folder (already ignored by `.gitignore`) containing:

- `sps_forge_keys/sps_forge_private_key.pem` — **Keep strictly secret.** Never commit or share this file.
- `sps_forge_keys/sps_forge_public_key.hex` — **Safe to commit.** Used by the app to verify release signatures.

## 3. Add the private key to GitHub Secrets

1. Open your **SPS Forge** repository on GitHub.
2. Go to **Settings** → **Secrets and variables** → **Actions**.
3. Click **New repository secret**.
4. Set **Name** to:
   ```text
   SPS_FORGE_UPDATE_PRIVATE_KEY
   ```
5. Open `sps_forge_keys/sps_forge_private_key.pem` in a plain text editor (for example, Notepad), copy the **entire** contents (including the `-----BEGIN PRIVATE KEY-----` and `-----END PRIVATE KEY-----` lines), and paste it into the **Secret** field.
6. Click **Add secret**.

## 4. Commit the public key

Copy the hex string printed by `tools/gen_update_key.py` (or the contents of `sps_forge_keys/sps_forge_public_key.hex`) into:

```text
rust/sps_forge_core/update_pubkey.txt
```

Then commit and push only the public key file:

```bash
git add rust/sps_forge_core/update_pubkey.txt
git commit -m "Add SPS Forge update verification public key"
git push
```

## 5. Back up your private key safely

Store a backup copy of `sps_forge_keys/sps_forge_private_key.pem` somewhere private outside the repository (for example, an encrypted drive or password manager). If you lose it, existing installs will not accept updates signed with a replacement key.
