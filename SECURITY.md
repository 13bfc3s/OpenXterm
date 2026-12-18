# Security Policy

OpenXterm is intended to handle SSH sessions, file transfers, credentials, and terminal output. Security reports are welcome.

## Reporting a Vulnerability

Report security concerns privately through GitHub: open the repository's **Security** tab and choose **Report a vulnerability**. Please do not open a public issue for a vulnerability.

Please include:

- Affected component.
- Steps to reproduce.
- Potential impact.
- Suggested mitigation, if known.

## Security Expectations

- No plaintext storage of secrets by default.
- No unsafe shell command construction for SSH/session launches.
- Clear host-key verification behavior.
- Logs must not leak credentials.
- Release artifacts are signed; see below.

## Verifying a Release

Releases are signed with the OpenXterm release key:

```text
019C 6BBF AC90 8D91 1961  8BE0 36B3 490B 4493 6147
ed25519, 13bfc3s, expires 2028-10-28
```

The same key is on the owner's GitHub profile (`https://github.com/13bfc3s.gpg`)
and in the repository at `packaging/signing-key.asc`. `install.sh` has it built
in and checks every release against it. To check a download by hand:

```bash
curl -fsSL https://github.com/13bfc3s.gpg | gpg --import
gpg --fingerprint 019C6BBFAC908D9119618BE036B3490B44936147   # compare with the above
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

The signature covers `SHA256SUMS`, which covers the tarball, the `.deb`, the
CycloneDX SBOM (`openxterm-<version>.cdx.json`) and
`install.sh`.
