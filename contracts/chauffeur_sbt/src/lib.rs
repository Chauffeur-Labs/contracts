#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short, vec, Address, Bytes, BytesN, Env, Map,
    Symbol, Vec,
};

// ── Storage Keys ───────────────────────────────────────

const ADMIN: Symbol = symbol_short!("ADMIN");
const ISSUERS: Symbol = symbol_short!("ISSUERS");
const CREDENTIAL_COUNT: Symbol = symbol_short!("C_COUNT");
const TRIP_COUNT: Symbol = symbol_short!("T_COUNT");

// ── Data Types ─────────────────────────────────────────

#[derive(Clone)]
#[contracttype]
pub enum CredentialType {
    ChauffeurClassA,
    ChauffeurClassB,
    ValetAttendant,
    FleetOperator,
}

#[derive(Clone)]
#[contracttype]
pub enum CredentialStatus {
    Active,
    Expired,
    Revoked,
    Suspended,
}

#[derive(Clone)]
#[contracttype]
pub struct Credential {
    pub id: u64,
    pub holder: Address,
    pub credential_type: CredentialType,
    pub status: CredentialStatus,
    pub issued_by: Address,
    pub issued_at: u64,
    pub expires_at: u64,
    pub revoked_at: u64,
    pub revocation_reason: Bytes,
    pub metadata_hash: BytesN<32>,
}

#[derive(Clone)]
#[contracttype]
pub struct TripRecord {
    pub id: u64,
    pub driver: Address,
    pub credential_id: u64,
    pub origin: Bytes,
    pub destination: Bytes,
    pub distance_km: u32,
    pub fare_amount: i128,
    pub fare_currency: Symbol,
    pub completed_at: u64,
    pub on_chain_hash: BytesN<32>,
}

#[derive(Clone)]
#[contracttype]
pub struct IssuerInfo {
    pub address: Address,
    pub issuer_type: Bytes,
    pub is_active: bool,
    pub registered_at: u64,
}

// ── Contract ───────────────────────────────────────────

#[contract]
pub struct ChauffeurSbt;

#[contractimpl]
impl ChauffeurSbt {
    /// Initialize the contract with an admin address.
    pub fn initialize(env: Env, admin: Address) {
        assert!(!env.storage().instance().has(&ADMIN), "Already initialized");
        admin.require_auth();
        env.storage().instance().set(&ADMIN, &admin);
        env.storage().instance().set(&CREDENTIAL_COUNT, &0u64);
        env.storage().instance().set(&TRIP_COUNT, &0u64);
    }

    // ── Issuer Management ──────────────────────────────

    /// Register an authorized attestation partner (issuer).
    pub fn register_issuer(
        env: Env,
        admin: Address,
        issuer: Address,
        issuer_type: Bytes,
    ) {
        admin.require_auth();
        Self::require_admin(&env, &admin);

        let info = IssuerInfo {
            address: issuer.clone(),
            issuer_type,
            is_active: true,
            registered_at: env.ledger().timestamp(),
        };

        let mut issuers: Map<Address, IssuerInfo> = env
            .storage()
            .persistent()
            .get(&ISSUERS)
            .unwrap_or(Map::new(&env));

        issuers.set(issuer, info);
        env.storage().persistent().set(&ISSUERS, &issuers);

        // Extend TTL for the issuers map
        env.storage()
            .persistent()
            .extend_ttl(&ISSUERS, 100_000, 500_000);
    }

    /// Deactivate an issuer.
    pub fn deactivate_issuer(env: Env, admin: Address, issuer: Address) {
        admin.require_auth();
        Self::require_admin(&env, &admin);

        let mut issuers: Map<Address, IssuerInfo> = env
            .storage()
            .persistent()
            .get(&ISSUERS)
            .expect("No issuers registered");

        let mut info = issuers.get(issuer.clone()).expect("Issuer not found");
        info.is_active = false;
        issuers.set(issuer, info);
        env.storage().persistent().set(&ISSUERS, &issuers);
    }

    // ── Internal Helpers ───────────────────────────────

    fn require_admin(env: &Env, addr: &Address) {
        let admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        assert!(*addr == admin, "Not admin");
    }

    fn require_active_issuer(env: &Env, issuer: &Address) {
        let issuers: Map<Address, IssuerInfo> = env
            .storage()
            .persistent()
            .get(&ISSUERS)
            .expect("No issuers registered");

        let info = issuers.get(issuer.clone()).expect("Not a registered issuer");
        assert!(info.is_active, "Issuer is deactivated");
    }

    fn credential_key(_env: &Env, id: u64) -> (Symbol, u64) {
        (symbol_short!("CRED"), id)
    }

    fn holder_credentials_key(_env: &Env, holder: &Address) -> (Symbol, Address) {
        (symbol_short!("H_CRED"), holder.clone())
    }

    fn trip_key(_env: &Env, id: u64) -> (Symbol, u64) {
        (symbol_short!("TRIP"), id)
    }

    fn driver_trips_key(_env: &Env, driver: &Address) -> (Symbol, Address) {
        (symbol_short!("D_TRIP"), driver.clone())
    }
}
