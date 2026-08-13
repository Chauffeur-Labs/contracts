# Chauffeur Labs — Soroban Smart Contracts

On-chain credential protocol for professional drivers and valet attendants, built on Stellar Soroban.

## Contracts

### `chauffeur_sbt`

Soulbound Token (SBT) contract for issuing non-transferable professional credentials.

**Features:**
- Mint soulbound credentials (Chauffeur Class A/B, Valet, Fleet Manager)
- Revoke, suspend, and unsuspend credentials
- Register and manage authorized issuers
- Record trip history on-chain
- Query credentials by holder, check validity status

**Functions:**
| Function | Auth | Description |
|---|---|---|
| `initialize` | — | Set admin address |
| `register_issuer` | Admin | Add an authorized issuer |
| `deactivate_issuer` | Admin | Remove an issuer |
| `mint_credential` | Issuer | Issue a new SBT to a driver |
| `revoke_credential` | Issuer | Permanently revoke a credential |
| `suspend_credential` | Issuer | Temporarily suspend a credential |
| `unsuspend_credential` | Issuer | Lift a suspension |
| `record_trip` | Issuer | Log a completed trip |
| `get_credential` | — | Read credential details |
| `is_credential_valid` | — | Check if credential is active |
| `get_holder_credentials` | — | List credentials for a wallet |

### `chauffeur_verify`

Verification logging contract for on-chain audit trails.

**Features:**
- Log verification events with verifier address, credential ID, and result
- Query verification history per verifier
- Track total verification count

## Build

```bash
cargo build --target wasm32-unknown-unknown --release
```

## Test

```bash
cargo test
```

All 10 tests cover: initialization, issuer management, minting, revocation, suspension, trip recording, credential queries, and driver trip history.

## Tech Stack

- **Soroban SDK** v27.0.6
- **Rust** 2021 edition
- **WASM** target (`cdylib`)
