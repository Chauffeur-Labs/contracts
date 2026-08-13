# Chauffeur Labs — Soroban Smart Contracts

On-chain credential protocol for professional drivers and valet attendants, built on Stellar Soroban.

## Contracts

### `chauffeur_sbt`

Soulbound Token (SBT) contract for issuing non-transferable professional credentials.

**Features:**
- Mint soulbound credentials (Chauffeur Class A/B, Valet, Fleet Manager)
- Revoke, suspend, unsuspend, and renew credentials
- Register and manage authorized issuers
- Transfer admin role
- Record trip history on-chain
- Query credentials by holder, check validity status
- Batch fetch credentials and trips
- Soroban events for off-chain indexing

**Functions:**
| Function | Auth | Description |
|---|---|---|
| `initialize` | — | Set admin address |
| `transfer_admin` | Admin | Transfer admin role to new address |
| `register_issuer` | Admin | Add an authorized issuer |
| `deactivate_issuer` | Admin | Remove an issuer |
| `mint_credential` | Issuer | Issue a new SBT to a driver |
| `revoke_credential` | Issuer | Permanently revoke a credential |
| `suspend_credential` | Admin | Temporarily suspend a credential |
| `unsuspend_credential` | Admin | Lift a suspension |
| `renew_credential` | Issuer | Extend credential expiry |
| `record_trip` | Driver/Admin | Log a completed trip |
| `get_credential` | — | Read credential details |
| `is_credential_valid` | — | Check if credential is active |
| `get_holder_credentials` | — | List credentials for a wallet |
| `get_credentials_batch` | — | Fetch multiple credentials by ID |
| `get_trips_batch` | — | Fetch multiple trips by ID |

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

17 tests total (12 SBT + 5 verify) covering: initialization, issuer management, admin transfer, minting, revocation, suspension, renewal, trip recording, credential queries, batch fetch, verification logging, and driver trip history.

## Tech Stack

- **Soroban SDK** v27.0.6
- **Rust** 2021 edition
- **WASM** target (`cdylib`)
