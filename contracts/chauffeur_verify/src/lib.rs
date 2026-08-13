#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, vec, Address, Env, Symbol, Vec,
};

const EVT_VERIFY: Symbol = symbol_short!("EVT_VER");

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
        let verifier_key = (symbol_short!("V_BY"), verifier.clone());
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

        env.events().publish((EVT_VERIFY, log_count), verifier);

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

// ── Tests ──────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup() -> (Env, ChauffeurVerifyClient<'static>, Address) {
        let env = Env::default();
        env.mock_all_auths();

        let sbt_contract = Address::generate(&env);
        let contract_id = env.register(ChauffeurVerify, ());
        let client = ChauffeurVerifyClient::new(&env, &contract_id);

        client.initialize(&sbt_contract);

        (env, client, sbt_contract)
    }

    #[test]
    fn test_initialize() {
        let (_env, client, _sbt) = setup();
        assert_eq!(client.get_log_count(), 0);
    }

    #[test]
    fn test_log_verification() {
        let (_env, client, _sbt) = setup();
        let verifier = Address::generate(&client.env);

        let log_id = client.log_verification(&verifier, &1, &VerificationResult::Valid);
        assert_eq!(log_id, 1);
        assert_eq!(client.get_log_count(), 1);

        let log = client.get_verification_log(&log_id);
        assert_eq!(log.credential_id, 1);
        assert_eq!(log.verifier, verifier);
        assert!(matches!(log.result, VerificationResult::Valid));
    }

    #[test]
    fn test_multiple_verifications() {
        let (_env, client, _sbt) = setup();
        let verifier1 = Address::generate(&client.env);
        let verifier2 = Address::generate(&client.env);

        client.log_verification(&verifier1, &1, &VerificationResult::Valid);
        client.log_verification(&verifier1, &2, &VerificationResult::Expired);
        client.log_verification(&verifier2, &1, &VerificationResult::Valid);

        assert_eq!(client.get_log_count(), 3);

        let logs_v1 = client.get_verifier_logs(&verifier1);
        assert_eq!(logs_v1.len(), 2);

        let logs_v2 = client.get_verifier_logs(&verifier2);
        assert_eq!(logs_v2.len(), 1);
    }

    #[test]
    fn test_verification_results() {
        let (_env, client, _sbt) = setup();
        let verifier = Address::generate(&client.env);

        let id1 = client.log_verification(&verifier, &1, &VerificationResult::Valid);
        let id2 = client.log_verification(&verifier, &2, &VerificationResult::Revoked);
        let id3 = client.log_verification(&verifier, &3, &VerificationResult::Suspended);
        let id4 = client.log_verification(&verifier, &4, &VerificationResult::NotFound);

        assert!(matches!(
            client.get_verification_log(&id1).result,
            VerificationResult::Valid
        ));
        assert!(matches!(
            client.get_verification_log(&id2).result,
            VerificationResult::Revoked
        ));
        assert!(matches!(
            client.get_verification_log(&id3).result,
            VerificationResult::Suspended
        ));
        assert!(matches!(
            client.get_verification_log(&id4).result,
            VerificationResult::NotFound
        ));
    }

    #[test]
    fn test_empty_verifier_logs() {
        let (_env, client, _sbt) = setup();
        let unknown_verifier = Address::generate(&client.env);

        let logs = client.get_verifier_logs(&unknown_verifier);
        assert_eq!(logs.len(), 0);
    }
}
