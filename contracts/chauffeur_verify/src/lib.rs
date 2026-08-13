#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, vec, Address, Env, Vec,
};

// ── Data Types ─────────────────────────────────────────

#[derive(Clone)]
#[contracttype]
pub enum VerificationResult {
    Valid,
    Expired,
    Revoked,
    Suspended,
    NotFound,
}

#[derive(Clone)]
#[contracttype]
pub struct VerificationResponse {
    pub result: VerificationResult,
    pub credential_id: u64,
    pub holder: Address,
    pub issued_at: u64,
    pub expires_at: u64,
    pub verified_at: u64,
}

#[derive(Clone)]
#[contracttype]
pub struct VerificationLog {
    pub credential_id: u64,
    pub verifier: Address,
    pub result: VerificationResult,
    pub verified_at: u64,
}

// ── Contract ───────────────────────────────────────────

#[contract]
pub struct ChauffeurVerify;

#[contractimpl]
impl ChauffeurVerify {
    /// Initialize the verification contract with a reference to the SBT contract.
    pub fn initialize(env: Env, sbt_contract: Address) {
        env.storage()
            .instance()
            .set(&symbol_short!("SBT_ADDR"), &sbt_contract);
    }

    /// Log a verification event. Called after verifying a credential.
    pub fn log_verification(
        env: Env,
        verifier: Address,
        credential_id: u64,
        result: VerificationResult,
    ) -> u64 {
        verifier.require_auth();

        let mut log_count: u64 = env
            .storage()
            .instance()
            .get(&symbol_short!("LOG_CNT"))
            .unwrap_or(0);
        log_count += 1;
        env.storage()
            .instance()
            .set(&symbol_short!("LOG_CNT"), &log_count);

        let log = VerificationLog {
            credential_id,
            verifier: verifier.clone(),
            result,
            verified_at: env.ledger().timestamp(),
        };

        let key = (symbol_short!("V_LOG"), log_count);
        env.storage().persistent().set(&key, &log);

        // Index verifier -> list of log IDs
        let verifier_key = (symbol_short!("V_BY"), verifier);
        let mut log_ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&verifier_key)
            .unwrap_or(vec![&env]);
        log_ids.push_back(log_count);
        env.storage().persistent().set(&verifier_key, &log_ids);

        // Extend TTLs
        env.storage().persistent().extend_ttl(&key, 100_000, 500_000);
        env.storage()
            .persistent()
            .extend_ttl(&verifier_key, 100_000, 500_000);

        log_count
    }

    /// Get a verification log by ID.
    pub fn get_verification_log(env: Env, log_id: u64) -> VerificationLog {
        let key = (symbol_short!("V_LOG"), log_id);
        env.storage()
            .persistent()
            .get(&key)
            .expect("Log not found")
    }

    /// Get all verification logs for a verifier.
    pub fn get_verifier_logs(env: Env, verifier: Address) -> Vec<u64> {
        let key = (symbol_short!("V_BY"), verifier);
        env.storage()
            .persistent()
            .get(&key)
            .unwrap_or(vec![&env])
    }

    /// Get the total number of verifications logged.
    pub fn get_log_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&symbol_short!("LOG_CNT"))
            .unwrap_or(0)
    }
}
