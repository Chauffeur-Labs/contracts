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

// ── Event Topics ───────────────────────────────────────

const EVT_MINT: Symbol = symbol_short!("EVT_MINT");
const EVT_REVOKE: Symbol = symbol_short!("EVT_REVOK");
const EVT_SUSPEND: Symbol = symbol_short!("EVT_SUSPN");
const EVT_UNSUSPEND: Symbol = symbol_short!("EVT_UNSUS");
const EVT_TRIP: Symbol = symbol_short!("EVT_TRIP");
const EVT_ISSUER: Symbol = symbol_short!("EVT_ISSR");
const EVT_DEACT: Symbol = symbol_short!("EVT_DEACT");
const EVT_ADMIN: Symbol = symbol_short!("EVT_ADMIN");
const EVT_RENEW: Symbol = symbol_short!("EVT_RENEW");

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

    /// Transfer admin role to a new address.
    pub fn transfer_admin(env: Env, current_admin: Address, new_admin: Address) {
        current_admin.require_auth();
        Self::require_admin(&env, &current_admin);

        env.storage().instance().set(&ADMIN, &new_admin);
        env.events().publish((EVT_ADMIN,), current_admin);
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

        issuers.set(issuer.clone(), info);
        env.storage().persistent().set(&ISSUERS, &issuers);

        // Extend TTL for the issuers map
        env.storage()
            .persistent()
            .extend_ttl(&ISSUERS, 100_000, 500_000);

        env.events().publish((EVT_ISSUER,), issuer);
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
        issuers.set(issuer.clone(), info);
        env.storage().persistent().set(&ISSUERS, &issuers);

        env.events().publish((EVT_DEACT,), issuer);
    }

    // ── Credential Issuance ────────────────────────────

    /// Mint a new Soulbound Token credential to a driver's address.
    pub fn mint_credential(
        env: Env,
        issuer: Address,
        holder: Address,
        credential_type: CredentialType,
        expires_at: u64,
        metadata_hash: BytesN<32>,
    ) -> u64 {
        issuer.require_auth();

        // Verify issuer is active
        Self::require_active_issuer(&env, &issuer);

        // Increment credential count
        let mut count: u64 = env
            .storage()
            .instance()
            .get(&CREDENTIAL_COUNT)
            .unwrap_or(0);
        count += 1;
        env.storage().instance().set(&CREDENTIAL_COUNT, &count);

        let credential = Credential {
            id: count,
            holder: holder.clone(),
            credential_type,
            status: CredentialStatus::Active,
            issued_by: issuer,
            issued_at: env.ledger().timestamp(),
            expires_at,
            revoked_at: 0,
            revocation_reason: Bytes::new(&env),
            metadata_hash,
        };

        // Store credential by ID
        let key = Self::credential_key(&env, count);
        env.storage().persistent().set(&key, &credential);

        // Index: holder -> list of credential IDs
        let holder_key = Self::holder_credentials_key(&env, &holder);
        let mut cred_ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&holder_key)
            .unwrap_or(vec![&env]);
        cred_ids.push_back(count);
        env.storage().persistent().set(&holder_key, &cred_ids);

        // Extend TTLs
        env.storage().persistent().extend_ttl(&key, 100_000, 500_000);
        env.storage()
            .persistent()
            .extend_ttl(&holder_key, 100_000, 500_000);

        env.events().publish((EVT_MINT, count), holder);

        count
    }

    /// Revoke a credential. Only the original issuer or admin can revoke.
    pub fn revoke_credential(
        env: Env,
        revoker: Address,
        credential_id: u64,
        reason: Bytes,
    ) {
        revoker.require_auth();

        let key = Self::credential_key(&env, credential_id);
        let mut credential: Credential = env
            .storage()
            .persistent()
            .get(&key)
            .expect("Credential not found");

        // Only issuer or admin can revoke
        let admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        assert!(
            revoker == credential.issued_by || revoker == admin,
            "Not authorized to revoke"
        );

        // Reject double-revocation so original reason/timestamp are preserved
        assert!(
            !matches!(credential.status, CredentialStatus::Revoked),
            "Credential is already revoked"
        );

        credential.status = CredentialStatus::Revoked;
        credential.revoked_at = env.ledger().timestamp();
        credential.revocation_reason = reason;

        env.storage().persistent().set(&key, &credential);

        env.events().publish((EVT_REVOKE, credential_id), revoker);
    }

    /// Suspend a credential temporarily. Only admin can suspend.
    pub fn suspend_credential(
        env: Env,
        admin: Address,
        credential_id: u64,
    ) {
        admin.require_auth();
        Self::require_admin(&env, &admin);

        let key = Self::credential_key(&env, credential_id);
        let mut credential: Credential = env
            .storage()
            .persistent()
            .get(&key)
            .expect("Credential not found");

        credential.status = CredentialStatus::Suspended;
        env.storage().persistent().set(&key, &credential);

        env.events().publish((EVT_SUSPEND, credential_id), admin);
    }

    /// Re-activate a suspended credential. Only admin can unsuspend.
    pub fn unsuspend_credential(
        env: Env,
        admin: Address,
        credential_id: u64,
    ) {
        admin.require_auth();
        Self::require_admin(&env, &admin);

        let key = Self::credential_key(&env, credential_id);
        let mut credential: Credential = env
            .storage()
            .persistent()
            .get(&key)
            .expect("Credential not found");

        assert!(
            matches!(credential.status, CredentialStatus::Suspended),
            "Credential is not suspended"
        );

        credential.status = CredentialStatus::Active;
        env.storage().persistent().set(&key, &credential);

        env.events().publish((EVT_UNSUSPEND, credential_id), admin);
    }

    /// Renew a credential by extending its expiry.
    pub fn renew_credential(
        env: Env,
        issuer: Address,
        credential_id: u64,
        new_expires_at: u64,
    ) {
        issuer.require_auth();
        Self::require_active_issuer(&env, &issuer);

        let key = Self::credential_key(&env, credential_id);
        let mut credential: Credential = env
            .storage()
            .persistent()
            .get(&key)
            .expect("Credential not found");

        // Only the original issuer can renew
        assert!(
            issuer == credential.issued_by,
            "Only original issuer can renew"
        );

        credential.expires_at = new_expires_at;
        // If it was expired, reactivate it
        if matches!(credential.status, CredentialStatus::Expired) {
            credential.status = CredentialStatus::Active;
        }

        env.storage().persistent().set(&key, &credential);

        env.events().publish((EVT_RENEW, credential_id), issuer);
    }

    // ── Trip Recording ─────────────────────────────────

    /// Record a completed trip on-chain.
    pub fn record_trip(
        env: Env,
        caller: Address,
        driver: Address,
        credential_id: u64,
        origin: Bytes,
        destination: Bytes,
        distance_km: u32,
        fare_amount: i128,
        fare_currency: Symbol,
        on_chain_hash: BytesN<32>,
    ) -> u64 {
        caller.require_auth();

        // Verify caller is the driver or an authorized fleet operator
        let admin: Address = env.storage().instance().get(&ADMIN).unwrap();
        assert!(
            caller == driver || caller == admin,
            "Not authorized to record trip"
        );

        // Increment trip count
        let mut count: u64 = env
            .storage()
            .instance()
            .get(&TRIP_COUNT)
            .unwrap_or(0);
        count += 1;
        env.storage().instance().set(&TRIP_COUNT, &count);

        let trip = TripRecord {
            id: count,
            driver: driver.clone(),
            credential_id,
            origin,
            destination,
            distance_km,
            fare_amount,
            fare_currency,
            completed_at: env.ledger().timestamp(),
            on_chain_hash,
        };

        let key = Self::trip_key(&env, count);
        env.storage().persistent().set(&key, &trip);

        // Index: driver -> list of trip IDs
        let driver_key = Self::driver_trips_key(&env, &driver);
        let mut trip_ids: Vec<u64> = env
            .storage()
            .persistent()
            .get(&driver_key)
            .unwrap_or(vec![&env]);
        trip_ids.push_back(count);
        env.storage().persistent().set(&driver_key, &trip_ids);

        // Extend TTLs
        env.storage().persistent().extend_ttl(&key, 100_000, 500_000);
        env.storage()
            .persistent()
            .extend_ttl(&driver_key, 100_000, 500_000);

        env.events().publish((EVT_TRIP, count), driver);

        count
    }

    // ── Read Functions ─────────────────────────────────

    /// Get a credential by ID.
    pub fn get_credential(env: Env, credential_id: u64) -> Credential {
        let key = Self::credential_key(&env, credential_id);
        env.storage()
            .persistent()
            .get(&key)
            .expect("Credential not found")
    }

    /// Check if a credential is currently valid (active and not expired).
    pub fn is_credential_valid(env: Env, credential_id: u64) -> bool {
        let key = Self::credential_key(&env, credential_id);
        let credential: Credential = match env.storage().persistent().get(&key) {
            Some(c) => c,
            None => return false,
        };

        match credential.status {
            CredentialStatus::Active => {
                if credential.expires_at == 0 {
                    return true; // No expiry
                }
                env.ledger().timestamp() <= credential.expires_at
            }
            _ => false,
        }
    }

    /// Get all credential IDs for a holder.
    pub fn get_holder_credentials(env: Env, holder: Address) -> Vec<u64> {
        let key = Self::holder_credentials_key(&env, &holder);
        env.storage()
            .persistent()
            .get(&key)
            .unwrap_or(vec![&env])
    }

    /// Get a trip record by ID.
    pub fn get_trip(env: Env, trip_id: u64) -> TripRecord {
        let key = Self::trip_key(&env, trip_id);
        env.storage()
            .persistent()
            .get(&key)
            .expect("Trip not found")
    }

    /// Get all trip IDs for a driver.
    pub fn get_driver_trips(env: Env, driver: Address) -> Vec<u64> {
        let key = Self::driver_trips_key(&env, &driver);
        env.storage()
            .persistent()
            .get(&key)
            .unwrap_or(vec![&env])
    }

    /// Get the total number of credentials issued.
    pub fn get_credential_count(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&CREDENTIAL_COUNT)
            .unwrap_or(0)
    }

    /// Get the total number of trips recorded.
    pub fn get_trip_count(env: Env) -> u64 {
        env.storage().instance().get(&TRIP_COUNT).unwrap_or(0)
    }

    /// Get issuer info.
    pub fn get_issuer(env: Env, issuer: Address) -> IssuerInfo {
        let issuers: Map<Address, IssuerInfo> = env
            .storage()
            .persistent()
            .get(&ISSUERS)
            .expect("No issuers registered");

        issuers.get(issuer).expect("Issuer not found")
    }

    /// Check if an address is an active issuer.
    pub fn is_active_issuer(env: Env, issuer: Address) -> bool {
        let issuers: Map<Address, IssuerInfo> = match env.storage().persistent().get(&ISSUERS) {
            Some(m) => m,
            None => return false,
        };

        match issuers.get(issuer) {
            Some(info) => info.is_active,
            None => false,
        }
    }

    /// Get multiple credentials by their IDs in a single call.
    pub fn get_credentials_batch(env: Env, credential_ids: Vec<u64>) -> Vec<Credential> {
        let mut results = Vec::new(&env);
        for id in credential_ids.iter() {
            let key = Self::credential_key(&env, id);
            if let Some(cred) = env.storage().persistent().get(&key) {
                results.push_back(cred);
            }
        }
        results
    }

    /// Get multiple trip records by their IDs in a single call.
    pub fn get_trips_batch(env: Env, trip_ids: Vec<u64>) -> Vec<TripRecord> {
        let mut results = Vec::new(&env);
        for id in trip_ids.iter() {
            let key = Self::trip_key(&env, id);
            if let Some(trip) = env.storage().persistent().get(&key) {
                results.push_back(trip);
            }
        }
        results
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

// ── Tests ──────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::testutils::Address as _;

    fn setup() -> (Env, ChauffeurSbtClient<'static>, Address, Address, Address) {
        let env = Env::default();
        env.mock_all_auths();

        let admin = Address::generate(&env);
        let issuer = Address::generate(&env);
        let driver = Address::generate(&env);

        let contract_id = env.register(ChauffeurSbt, ());
        let client = ChauffeurSbtClient::new(&env, &contract_id);

        client.initialize(&admin);

        // Register issuer
        client.register_issuer(
            &admin,
            &issuer,
            &Bytes::from_slice(&env, b"background_check"),
        );

        (env, client, admin, issuer, driver)
    }

    #[test]
    fn test_initialize() {
        let (_env, client, _admin, _, _) = setup();
        assert_eq!(client.get_credential_count(), 0);
        assert_eq!(client.get_trip_count(), 0);
    }

    #[test]
    fn test_register_issuer() {
        let (_, client, _, issuer, _) = setup();
        assert!(client.is_active_issuer(&issuer));
    }

    #[test]
    fn test_mint_credential() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassB,
            &0, // no expiry
            &metadata_hash,
        );

        assert_eq!(cred_id, 1);
        assert_eq!(client.get_credential_count(), 1);

        let cred = client.get_credential(&cred_id);
        assert_eq!(cred.id, 1);
        assert_eq!(cred.holder, driver);
        assert!(matches!(cred.status, CredentialStatus::Active));
    }

    #[test]
    fn test_revoke_credential() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ValetAttendant,
            &0,
            &metadata_hash,
        );

        let reason = Bytes::from_slice(&env, b"License expired");
        client.revoke_credential(&issuer, &cred_id, &reason);

        let cred = client.get_credential(&cred_id);
        assert!(matches!(cred.status, CredentialStatus::Revoked));
    }

    #[test]
    #[should_panic(expected = "Credential is already revoked")]
    fn test_revoke_already_revoked_credential() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ValetAttendant,
            &0,
            &metadata_hash,
        );

        let reason = Bytes::from_slice(&env, b"License expired");
        client.revoke_credential(&issuer, &cred_id, &reason);

        // Second revoke must fail and leave original revocation intact
        let other_reason = Bytes::from_slice(&env, b"Different reason");
        client.revoke_credential(&issuer, &cred_id, &other_reason);
    }

    #[test]
    fn test_is_credential_valid() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassA,
            &0,
            &metadata_hash,
        );

        assert!(client.is_credential_valid(&cred_id));
    }

    #[test]
    fn test_suspend_and_unsuspend() {
        let (env, client, admin, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::FleetOperator,
            &0,
            &metadata_hash,
        );

        client.suspend_credential(&admin, &cred_id);
        assert!(!client.is_credential_valid(&cred_id));

        client.unsuspend_credential(&admin, &cred_id);
        assert!(client.is_credential_valid(&cred_id));
    }

    #[test]
    fn test_record_trip() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassB,
            &0,
            &metadata_hash,
        );

        let origin = Bytes::from_slice(&env, b"Hotel Ritz");
        let destination = Bytes::from_slice(&env, b"Airport JFK");
        let hash = BytesN::from_array(&env, &[1u8; 32]);

        let trip_id = client.record_trip(
            &driver,
            &driver,
            &cred_id,
            &origin,
            &destination,
            &25,
            &150_00,
            &symbol_short!("USD"),
            &hash,
        );

        assert_eq!(trip_id, 1);
        assert_eq!(client.get_trip_count(), 1);

        let trip = client.get_trip(&trip_id);
        assert_eq!(trip.id, 1);
        assert_eq!(trip.driver, driver);
        assert_eq!(trip.distance_km, 25);
    }

    #[test]
    fn test_get_holder_credentials() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);

        client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassA,
            &0,
            &metadata_hash,
        );
        client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ValetAttendant,
            &0,
            &metadata_hash,
        );

        let creds = client.get_holder_credentials(&driver);
        assert_eq!(creds.len(), 2);
    }

    #[test]
    fn test_deactivate_issuer() {
        let (_, client, admin, issuer, _) = setup();

        client.deactivate_issuer(&admin, &issuer);
        assert!(!client.is_active_issuer(&issuer));
    }

    #[test]
    fn test_get_driver_trips() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassB,
            &0,
            &metadata_hash,
        );

        let origin = Bytes::from_slice(&env, b"A");
        let dest = Bytes::from_slice(&env, b"B");
        let hash = BytesN::from_array(&env, &[1u8; 32]);

        client.record_trip(&driver, &driver, &cred_id, &origin, &dest, &10, &50_00, &symbol_short!("USD"), &hash);
        client.record_trip(&driver, &driver, &cred_id, &dest, &origin, &10, &50_00, &symbol_short!("USD"), &hash);

        let trips = client.get_driver_trips(&driver);
        assert_eq!(trips.len(), 2);
    }

    #[test]
    fn test_transfer_admin() {
        let (_, client, admin, _, _) = setup();
        let new_admin = Address::generate(&client.env);

        client.transfer_admin(&admin, &new_admin);

        // Old admin should no longer be able to manage issuers
        // New admin should work — try registering an issuer
        let issuer2 = Address::generate(&client.env);
        client.register_issuer(
            &new_admin,
            &issuer2,
            &Bytes::from_slice(&client.env, b"fleet"),
        );
        assert!(client.is_active_issuer(&issuer2));
    }

    #[test]
    fn test_renew_credential() {
        let (env, client, _, issuer, driver) = setup();

        let metadata_hash = BytesN::from_array(&env, &[0u8; 32]);
        let cred_id = client.mint_credential(
            &issuer,
            &driver,
            &CredentialType::ChauffeurClassB,
            &1000, // expires at timestamp 1000
            &metadata_hash,
        );

        // Renew with a new expiry
        client.renew_credential(&issuer, &cred_id, &5000);

        let cred = client.get_credential(&cred_id);
        assert_eq!(cred.expires_at, 5000);
        assert!(matches!(cred.status, CredentialStatus::Active));
    }
}
