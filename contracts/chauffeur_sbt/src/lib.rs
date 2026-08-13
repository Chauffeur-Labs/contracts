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
impl ChauffeurSbt {}
