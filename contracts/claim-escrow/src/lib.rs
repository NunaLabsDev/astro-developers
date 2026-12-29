#![no_std]
#![allow(clippy::too_many_arguments, deprecated)]

use astrowallet_claim_escrow_math::{
    compute_claim_ttl_ledgers as math_compute_claim_ttl_ledgers, compute_drop_refund_amount,
    validate_expiry_extension, validate_rescue_excess, validate_upgrade_delay,
    validate_upgrade_execution, verify_post_transfer_solvency, MathError, CLAIM_TTL_MAX_LEDGERS,
    DAY_IN_LEDGERS_CONSERVATIVE, DEFAULT_UPGRADE_DELAY_SECS, MAX_CLAIM_DURATION_SECS,
    MAX_DROP_CLAIMS, MAX_DROP_TOTAL_LIFETIME_SECS, UPGRADE_EXECUTION_WINDOW_SECS,
};
use soroban_sdk::{
    contract, contracterror, contractimpl, contractmeta, contracttype, panic_with_error,
    symbol_short, token, xdr::ToXdr, Address, Bytes, BytesN, Env, Vec,
};

contractmeta!(key = "binver", val = "3.2.0");
contractmeta!(key = "name", val = "astrowallet-claim-escrow");

const ESCROWED_BALANCE_TTL_THRESHOLD: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 45;
const TERMINAL_TTL_LEDGERS: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 7;
const INSTANCE_TTL_THRESHOLD: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 45;
const INSTANCE_TTL_EXTEND_TO: u32 = CLAIM_TTL_MAX_LEDGERS;
const MAX_BATCH_CLAIMS: u32 = 25;

fn map_math_err(err: MathError) -> ClaimError {
    match err {
        MathError::InvalidAmount => ClaimError::InvalidAmount,
        MathError::InvalidExpiry => ClaimError::InvalidExpiry,
        MathError::DurationTooLong => ClaimError::DurationTooLong,
        MathError::InsufficientExcess => ClaimError::InsufficientExcess,
        MathError::Overflow => ClaimError::Overflow,
        MathError::DropExhausted => ClaimError::DropExhausted,
        MathError::UpgradesLocked => ClaimError::UpgradesLocked,
        MathError::AlreadyExists => ClaimError::AlreadyExists,
        MathError::InvalidUpgradeDelay => ClaimError::InvalidUpgradeDelay,
        MathError::UpgradeTimelockActive => ClaimError::UpgradeTimelockActive,
        MathError::UpgradeProposalExpired => ClaimError::UpgradeProposalExpired,
    }
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum ClaimError {
    AlreadyExists = 1,
    NotFound = 2,
    InvalidAmount = 3,
    InvalidExpiry = 4,
    NotOpen = 5,
    Expired = 6,
    NotExpiredYet = 7,
    InvalidAddress = 8,
    DurationTooLong = 9,
    InvalidClaimKey = 10,
    UnsupportedTokenBehavior = 11,
    NotCancellable = 12,
    DepositsPaused = 13,
    AlreadyInitialized = 14,
    NotInitialized = 15,
    InsufficientExcess = 16,
    Overflow = 17,
    /// Reserved discriminant (Soroban host enforces non-reentrancy; contract follows CEI).
    Reentrancy = 18,
    NoPendingGuardian = 19,
    UpgradesLocked = 20,
    BatchEmpty = 21,
    BatchTooLarge = 22,
    InvalidMaxClaims = 23,
    DropExhausted = 24,
    AlreadyClaimedDrop = 25,
    NoPendingUpgrade = 26,
    UpgradeTimelockActive = 27,
    InvalidUpgradeHash = 28,
    InvalidUpgradeDelay = 29,
    UpgradeProposalExpired = 30,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum ClaimStatus {
    Open = 0,
    Claimed = 1,
    Refunded = 2,
    Cancelled = 3,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    Claim(BytesN<32>),
    Guardian,
    DepositsPaused,
    EscrowedBalance(Address),
    Initialized,
    PendingGuardian,
    UpgradesLocked,
    Drop(BytesN<32>),
    DropReceipt(BytesN<32>, Address),
    PendingUpgrade,
    UpgradeDelaySecs,
    DropMaxExpiry(BytesN<32>),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingUpgrade {
    pub new_wasm_hash: BytesN<32>,
    pub execute_after: u64,
    pub expires_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimDeposit {
    pub sender: Address,
    pub token: Address,
    pub amount: i128,
    pub claim_pubkey: BytesN<32>,
    pub expires_at: u64,
    pub cancellable: bool,
    pub status: ClaimStatus,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchClaimItem {
    pub claim_id: BytesN<32>,
    pub amount: i128,
    pub claim_pubkey: BytesN<32>,
    pub expires_at: u64,
    pub cancellable: bool,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MultiClaimDrop {
    pub sender: Address,
    pub token: Address,
    pub amount_per_claim: i128,
    pub max_claims: u32,
    pub claimed_count: u32,
    pub claim_pubkey: BytesN<32>,
    pub expires_at: u64,
    pub cancellable: bool,
    pub status: ClaimStatus,
}

fn compute_claim_ttl_ledgers(now: u64, expires_at: u64) -> u32 {
    math_compute_claim_ttl_ledgers(now, expires_at)
}

fn build_claim_sign_payload(env: &Env, claim_id: &BytesN<32>, recipient: &Address) -> Bytes {
    let mut payload = Bytes::from_slice(env, b"AW_CLAIM_V2:");
    payload.append(&env.current_contract_address().to_xdr(env));
    payload.append(&claim_id.clone().into());
    payload.append(&recipient.to_xdr(env));
    payload
}

fn extend_instance_ttl(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_TTL_THRESHOLD, INSTANCE_TTL_EXTEND_TO);
}

fn require_guardian(env: &Env) -> Result<Address, ClaimError> {
    let guardian: Address = env
        .storage()
        .instance()
        .get(&DataKey::Guardian)
        .ok_or(ClaimError::NotInitialized)?;
    guardian.require_auth();
    Ok(guardian)
}

fn has_any_record(env: &Env, id: &BytesN<32>) -> bool {
    env.storage().persistent().has(&DataKey::Claim(id.clone()))
        || env.storage().persistent().has(&DataKey::Drop(id.clone()))
}

fn validate_deposit_params(
    env: &Env,
    amount: i128,
    claim_pubkey: &BytesN<32>,
    now: u64,
    expires_at: u64,
) -> Result<(), ClaimError> {
    let zero_key = BytesN::from_array(env, &[0u8; 32]);
    if *claim_pubkey == zero_key {
        return Err(ClaimError::InvalidClaimKey);
    }
    if amount <= 0 {
        return Err(ClaimError::InvalidAmount);
    }
    if expires_at <= now {
        return Err(ClaimError::InvalidExpiry);
    }
    if expires_at - now > MAX_CLAIM_DURATION_SECS {
        return Err(ClaimError::DurationTooLong);
    }
    Ok(())
}

/// Transfers `amount` of `token` from `sender` into the escrow and verifies exact balance delta
/// so fee-on-transfer / rebasing tokens cannot make escrow accounting insolvent.
fn verify_exact_token_deposit(
    env: &Env,
    sender: &Address,
    token: &Address,
    amount: i128,
) -> Result<(), ClaimError> {
    let contract_addr = env.current_contract_address();
    let token_client = token::Client::new(env, token);
    let bal_before = token_client.balance(&contract_addr);
    token_client.transfer(sender, &contract_addr, &amount);
    let bal_after = token_client.balance(&contract_addr);
    let received = bal_after
        .checked_sub(bal_before)
        .ok_or(ClaimError::UnsupportedTokenBehavior)?;
    if received != amount {
        return Err(ClaimError::UnsupportedTokenBehavior);
    }
    Ok(())
}

fn increase_escrowed_balance(env: &Env, token: &Address, amount: i128) {
    let key = DataKey::EscrowedBalance(token.clone());
    let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);
    let next = match current.checked_add(amount) {
        Some(v) => v,
        None => panic_with_error!(env, ClaimError::Overflow),
    };
    env.storage().persistent().set(&key, &next);
    env.storage().persistent().extend_ttl(
        &key,
        ESCROWED_BALANCE_TTL_THRESHOLD,
        CLAIM_TTL_MAX_LEDGERS,
    );
}

fn decrease_escrowed_balance(env: &Env, token: &Address, amount: i128) {
    let key = DataKey::EscrowedBalance(token.clone());
    let current: i128 = env.storage().persistent().get(&key).unwrap_or(0);
    let next = match current.checked_sub(amount) {
        Some(v) => v,
        None => panic_with_error!(env, ClaimError::Overflow),
    };
    if next == 0 {
        // Reclaim persistent storage entry instead of paying 60-day rent on a zero balance.
        env.storage().persistent().remove(&key);
    } else {
        env.storage().persistent().set(&key, &next);
        env.storage().persistent().extend_ttl(
            &key,
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
    }
}

fn transfer_and_verify_solvency(
    env: &Env,
    token: &Address,
    destination: &Address,
    amount: i128,
) -> Result<(), ClaimError> {
    let contract_addr = env.current_contract_address();
    let escrowed_after: i128 = env
        .storage()
        .persistent()
        .get(&DataKey::EscrowedBalance(token.clone()))
        .unwrap_or(0);
    let token_client = token::Client::new(env, token);
    token_client.transfer(&contract_addr, destination, &amount);
    if !verify_post_transfer_solvency(token_client.balance(&contract_addr), escrowed_after) {
        return Err(ClaimError::UnsupportedTokenBehavior);
    }
    Ok(())
}

fn write_terminal_deposit(env: &Env, key: &DataKey, deposit: &ClaimDeposit) {
    env.storage().persistent().set(key, deposit);
    env.storage()
        .persistent()
        .extend_ttl(key, TERMINAL_TTL_LEDGERS / 2, TERMINAL_TTL_LEDGERS);
    extend_instance_ttl(env);
}

fn write_terminal_drop(env: &Env, key: &DataKey, drop: &MultiClaimDrop) {
    env.storage().persistent().set(key, drop);
    env.storage()
        .persistent()
        .extend_ttl(key, TERMINAL_TTL_LEDGERS / 2, TERMINAL_TTL_LEDGERS);
    extend_instance_ttl(env);
}

fn refund_claim_inner(
    env: &Env,
    claim_id: BytesN<32>,
    explicit_destination: Option<Address>,
) -> Result<(), ClaimError> {
    let key = DataKey::Claim(claim_id.clone());
    let mut deposit: ClaimDeposit = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(ClaimError::NotFound)?;

    let destination = match explicit_destination {
        Some(dest) => {
            deposit.sender.require_auth();
            if dest == env.current_contract_address() {
                return Err(ClaimError::InvalidAddress);
            }
            dest
        }
        None => deposit.sender.clone(),
    };

    if deposit.status != ClaimStatus::Open {
        return Err(ClaimError::NotOpen);
    }
    if env.ledger().timestamp() <= deposit.expires_at {
        return Err(ClaimError::NotExpiredYet);
    }

    deposit.status = ClaimStatus::Refunded;
    decrease_escrowed_balance(env, &deposit.token, deposit.amount);
    write_terminal_deposit(env, &key, &deposit);

    transfer_and_verify_solvency(env, &deposit.token, &destination, deposit.amount)?;

    env.events().publish(
        (symbol_short!("claim"), symbol_short!("refunded"), claim_id),
        (destination, deposit.token, deposit.amount),
    );
    Ok(())
}

fn cancel_claim_inner(
    env: &Env,
    claim_id: BytesN<32>,
    explicit_destination: Option<Address>,
) -> Result<(), ClaimError> {
    let key = DataKey::Claim(claim_id.clone());
    let mut deposit: ClaimDeposit = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(ClaimError::NotFound)?;

    deposit.sender.require_auth();

    let destination = match explicit_destination {
        Some(dest) => {
            if dest == env.current_contract_address() {
                return Err(ClaimError::InvalidAddress);
            }
            dest
        }
        None => deposit.sender.clone(),
    };

    if deposit.status != ClaimStatus::Open {
        return Err(ClaimError::NotOpen);
    }
    if !deposit.cancellable {
        return Err(ClaimError::NotCancellable);
    }

    deposit.status = ClaimStatus::Cancelled;
    decrease_escrowed_balance(env, &deposit.token, deposit.amount);
    write_terminal_deposit(env, &key, &deposit);

    transfer_and_verify_solvency(env, &deposit.token, &destination, deposit.amount)?;

    env.events().publish(
        (symbol_short!("claim"), symbol_short!("cancelled"), claim_id),
        (destination, deposit.token, deposit.amount),
    );
    Ok(())
}

fn refund_drop_inner(
    env: &Env,
    drop_id: BytesN<32>,
    explicit_destination: Option<Address>,
) -> Result<(), ClaimError> {
    let key = DataKey::Drop(drop_id.clone());
    let mut drop: MultiClaimDrop = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(ClaimError::NotFound)?;

    let destination = match explicit_destination {
        Some(dest) => {
            drop.sender.require_auth();
            if dest == env.current_contract_address() {
                return Err(ClaimError::InvalidAddress);
            }
            dest
        }
        None => drop.sender.clone(),
    };

    if drop.status != ClaimStatus::Open {
        return Err(ClaimError::NotOpen);
    }
    if env.ledger().timestamp() <= drop.expires_at {
        return Err(ClaimError::NotExpiredYet);
    }

    let refund_amount =
        compute_drop_refund_amount(drop.amount_per_claim, drop.max_claims, drop.claimed_count)
            .map_err(map_math_err)?;

    drop.status = ClaimStatus::Refunded;
    decrease_escrowed_balance(env, &drop.token, refund_amount);
    write_terminal_drop(env, &key, &drop);

    transfer_and_verify_solvency(env, &drop.token, &destination, refund_amount)?;

    env.events().publish(
        (symbol_short!("drop"), symbol_short!("refunded"), drop_id),
        (destination, drop.token, refund_amount),
    );
    Ok(())
}

fn cancel_drop_inner(
    env: &Env,
    drop_id: BytesN<32>,
    explicit_destination: Option<Address>,
) -> Result<(), ClaimError> {
    let key = DataKey::Drop(drop_id.clone());
    let mut drop: MultiClaimDrop = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(ClaimError::NotFound)?;

    drop.sender.require_auth();

    let destination = match explicit_destination {
        Some(dest) => {
            if dest == env.current_contract_address() {
                return Err(ClaimError::InvalidAddress);
            }
            dest
        }
        None => drop.sender.clone(),
    };

    if drop.status != ClaimStatus::Open {
        return Err(ClaimError::NotOpen);
    }
    if !drop.cancellable {
        return Err(ClaimError::NotCancellable);
    }

    let refund_amount =
        compute_drop_refund_amount(drop.amount_per_claim, drop.max_claims, drop.claimed_count)
            .map_err(map_math_err)?;

    drop.status = ClaimStatus::Cancelled;
    decrease_escrowed_balance(env, &drop.token, refund_amount);
    write_terminal_drop(env, &key, &drop);

    transfer_and_verify_solvency(env, &drop.token, &destination, refund_amount)?;

    env.events().publish(
        (symbol_short!("drop"), symbol_short!("cancelled"), drop_id),
        (destination, drop.token, refund_amount),
    );
    Ok(())
}

#[contract]
pub struct ClaimEscrowContract;

#[allow(clippy::too_many_arguments)]
#[contractimpl]
impl ClaimEscrowContract {
    /// Contract schema version (`3`).
    pub fn version(_env: Env) -> u32 {
        3
    }

    /// Atomic deploy-time initialization sealing post-deploy `init()` front-running.
    pub fn __constructor(env: Env, guardian: Option<Address>) {
        env.storage().instance().set(&DataKey::Initialized, &true);
        env.storage()
            .instance()
            .set(&DataKey::DepositsPaused, &false);
        env.storage()
            .instance()
            .set(&DataKey::UpgradesLocked, &false);
        env.storage()
            .instance()
            .set(&DataKey::UpgradeDelaySecs, &DEFAULT_UPGRADE_DELAY_SECS);
        if let Some(g) = guardian {
            if g == env.current_contract_address() {
                panic_with_error!(&env, ClaimError::InvalidAddress);
            }
            env.storage().instance().set(&DataKey::Guardian, &g);

            env.events()
                .publish((symbol_short!("escrow"), symbol_short!("init")), g);
        }
        extend_instance_ttl(&env);
    }

    /// Legacy single-use initializer when deployed without constructor arguments.
    pub fn init(env: Env, guardian: Address) -> Result<(), ClaimError> {
        if env.storage().instance().has(&DataKey::Initialized)
            || env.storage().instance().has(&DataKey::Guardian)
        {
            return Err(ClaimError::AlreadyInitialized);
        }
        if guardian == env.current_contract_address() {
            return Err(ClaimError::InvalidAddress);
        }
        guardian.require_auth();
        env.storage().instance().set(&DataKey::Initialized, &true);
        env.storage().instance().set(&DataKey::Guardian, &guardian);
        env.storage()
            .instance()
            .set(&DataKey::DepositsPaused, &false);
        env.storage()
            .instance()
            .set(&DataKey::UpgradesLocked, &false);
        env.storage()
            .instance()
            .set(&DataKey::UpgradeDelaySecs, &DEFAULT_UPGRADE_DELAY_SECS);
        extend_instance_ttl(&env);

        env.events()
            .publish((symbol_short!("escrow"), symbol_short!("init")), guardian);
        Ok(())
    }

    /// Active governance guardian address, if configured.
    pub fn get_guardian(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::Guardian)
    }

    /// Pending guardian awaiting 2-step acceptance, if any.
    pub fn get_pending_guardian(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::PendingGuardian)
    }

    /// Step 1 of 2-step guardian rotation: nominates `new_guardian`.
    pub fn propose_guardian(env: Env, new_guardian: Address) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        if new_guardian == env.current_contract_address() || new_guardian == guardian {
            return Err(ClaimError::InvalidAddress);
        }
        env.storage()
            .instance()
            .set(&DataKey::PendingGuardian, &new_guardian);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("prop_g"), guardian),
            new_guardian,
        );
        Ok(())
    }

    /// Cancels an unaccepted pending guardian nomination.
    pub fn cancel_guardian(env: Env) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        if !env.storage().instance().has(&DataKey::PendingGuardian) {
            return Err(ClaimError::NoPendingGuardian);
        }
        env.storage().instance().remove(&DataKey::PendingGuardian);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("canc_g"), guardian),
            true,
        );
        Ok(())
    }

    /// Step 2 of 2-step guardian rotation: nominated address accepts the role.
    pub fn accept_guardian(env: Env) -> Result<(), ClaimError> {
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingGuardian)
            .ok_or(ClaimError::NoPendingGuardian)?;
        pending.require_auth();

        env.storage().instance().set(&DataKey::Guardian, &pending);
        env.storage().instance().remove(&DataKey::PendingGuardian);
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        extend_instance_ttl(&env);

        env.events()
            .publish((symbol_short!("escrow"), symbol_short!("acc_g")), pending);
        Ok(())
    }

    /// Whether future WASM upgrades are permanently locked.
    pub fn is_upgrades_locked(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::UpgradesLocked)
            .unwrap_or(false)
    }

    /// Active upgrade timelock delay in seconds (`>= 48h`).
    pub fn get_upgrade_delay(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::UpgradeDelaySecs)
            .unwrap_or(DEFAULT_UPGRADE_DELAY_SECS)
    }

    /// Updates upgrade timelock delay monotonically (`current..=30d`); blocked while an upgrade is pending.
    pub fn set_upgrade_delay(env: Env, delay_secs: u64) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        let locked = Self::is_upgrades_locked(env.clone());
        let has_pending = env.storage().instance().has(&DataKey::PendingUpgrade);
        let current_delay = Self::get_upgrade_delay(env.clone());
        validate_upgrade_delay(current_delay, delay_secs, locked, has_pending)
            .map_err(map_math_err)?;
        env.storage()
            .instance()
            .set(&DataKey::UpgradeDelaySecs, &delay_secs);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("upg_dly"), guardian),
            delay_secs,
        );
        Ok(())
    }

    /// Pending timelocked WASM upgrade, if scheduled.
    pub fn get_pending_upgrade(env: Env) -> Option<PendingUpgrade> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }

    /// Schedules a WASM upgrade subject to the mandatory `>= 48h` timelock.
    pub fn propose_upgrade(
        env: Env,
        new_wasm_hash: BytesN<32>,
    ) -> Result<PendingUpgrade, ClaimError> {
        let guardian = require_guardian(&env)?;
        if Self::is_upgrades_locked(env.clone()) {
            return Err(ClaimError::UpgradesLocked);
        }
        if env.storage().instance().has(&DataKey::PendingUpgrade) {
            return Err(ClaimError::AlreadyExists);
        }
        let zero_hash = BytesN::from_array(&env, &[0u8; 32]);
        if new_wasm_hash == zero_hash {
            return Err(ClaimError::InvalidUpgradeHash);
        }
        let delay = Self::get_upgrade_delay(env.clone());
        let execute_after = env
            .ledger()
            .timestamp()
            .checked_add(delay)
            .ok_or(ClaimError::Overflow)?;
        let expires_at = execute_after
            .checked_add(UPGRADE_EXECUTION_WINDOW_SECS)
            .ok_or(ClaimError::Overflow)?;
        let pending = PendingUpgrade {
            new_wasm_hash: new_wasm_hash.clone(),
            execute_after,
            expires_at,
        };
        env.storage()
            .instance()
            .set(&DataKey::PendingUpgrade, &pending);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("prop_upg"), guardian),
            (new_wasm_hash, execute_after),
        );
        Ok(pending)
    }

    /// Executes a scheduled WASM upgrade after its timelock has elapsed.
    pub fn execute_upgrade(env: Env) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        if Self::is_upgrades_locked(env.clone()) {
            return Err(ClaimError::UpgradesLocked);
        }
        let pending: PendingUpgrade = env
            .storage()
            .instance()
            .get(&DataKey::PendingUpgrade)
            .ok_or(ClaimError::NoPendingUpgrade)?;
        let now = env.ledger().timestamp();
        validate_upgrade_execution(now, pending.execute_after, pending.expires_at, false)
            .map_err(map_math_err)?;
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("upgraded"), guardian),
            pending.new_wasm_hash.clone(),
        );
        env.deployer()
            .update_current_contract_wasm(pending.new_wasm_hash);
        Ok(())
    }

    /// Cancels a pending timelocked WASM upgrade.
    pub fn cancel_upgrade(env: Env) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        if !env.storage().instance().has(&DataKey::PendingUpgrade) {
            return Err(ClaimError::NoPendingUpgrade);
        }
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("canc_upg"), guardian),
            true,
        );
        Ok(())
    }

    /// Irreversibly locks future WASM upgrades and clears any pending proposal.
    pub fn lock_upgrades(env: Env) -> Result<(), ClaimError> {
        let guardian = require_guardian(&env)?;
        env.storage()
            .instance()
            .set(&DataKey::UpgradesLocked, &true);
        env.storage().instance().remove(&DataKey::PendingUpgrade);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("lock_upg")),
            guardian,
        );
        Ok(())
    }

    /// Circuit breaker pausing *new* deposits only; claims, cancellations, and refunds stay open.
    pub fn set_deposits_paused(env: Env, paused: bool) -> Result<(), ClaimError> {
        require_guardian(&env)?;

        env.storage()
            .instance()
            .set(&DataKey::DepositsPaused, &paused);
        extend_instance_ttl(&env);

        env.events()
            .publish((symbol_short!("escrow"), symbol_short!("paused")), paused);
        Ok(())
    }

    /// Whether new deposits are paused.
    pub fn is_deposits_paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::DepositsPaused)
            .unwrap_or(false)
    }

    /// Total `token` amount locked across open claims and drops.
    pub fn get_escrowed_balance(env: Env, token: Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::EscrowedBalance(token))
            .unwrap_or(0)
    }

    /// Permissionless TTL keeper for contract instance/WASM and active `EscrowedBalance` entries.
    pub fn extend_ttl(env: Env, tokens: Vec<Address>) -> Result<(), ClaimError> {
        if tokens.len() > MAX_BATCH_CLAIMS {
            return Err(ClaimError::BatchTooLarge);
        }
        extend_instance_ttl(&env);
        for tok in tokens.iter() {
            if Self::get_escrowed_balance(env.clone(), tok.clone()) > 0 {
                env.storage().persistent().extend_ttl(
                    &DataKey::EscrowedBalance(tok),
                    ESCROWED_BALANCE_TTL_THRESHOLD,
                    CLAIM_TTL_MAX_LEDGERS,
                );
            }
        }
        Ok(())
    }

    /// Rescues accidental direct token transfers above `EscrowedBalance`.
    pub fn rescue_excess(
        env: Env,
        token: Address,
        to: Address,
        amount: i128,
    ) -> Result<(), ClaimError> {
        require_guardian(&env)?;

        let contract_addr = env.current_contract_address();
        if token == contract_addr || to == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }
        if amount <= 0 {
            return Err(ClaimError::InvalidAmount);
        }

        let token_client = token::Client::new(&env, &token);
        let total_balance = token_client.balance(&contract_addr);
        let escrowed = Self::get_escrowed_balance(env.clone(), token.clone());
        validate_rescue_excess(total_balance, escrowed, amount).map_err(map_math_err)?;

        token_client.transfer(&contract_addr, &to, &amount);
        if !verify_post_transfer_solvency(token_client.balance(&contract_addr), escrowed) {
            return Err(ClaimError::UnsupportedTokenBehavior);
        }
        if escrowed > 0 {
            env.storage().persistent().extend_ttl(
                &DataKey::EscrowedBalance(token.clone()),
                ESCROWED_BALANCE_TTL_THRESHOLD,
                CLAIM_TTL_MAX_LEDGERS,
            );
        }
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("escrow"), symbol_short!("rescued"), token),
            (to, amount),
        );
        Ok(())
    }

    /// Locks `amount` of `token` into escrow authorized by ephemeral Ed25519 `claim_pubkey`.
    #[allow(clippy::too_many_arguments)]
    pub fn create_claim(
        env: Env,
        claim_id: BytesN<32>,
        sender: Address,
        token: Address,
        amount: i128,
        claim_pubkey: BytesN<32>,
        expires_at: u64,
        cancellable: bool,
    ) -> Result<(), ClaimError> {
        sender.require_auth();
        if Self::is_deposits_paused(env.clone()) {
            return Err(ClaimError::DepositsPaused);
        }

        let contract_addr = env.current_contract_address();
        if sender == contract_addr || token == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }
        let now = env.ledger().timestamp();
        validate_deposit_params(&env, amount, &claim_pubkey, now, expires_at)?;

        if has_any_record(&env, &claim_id) {
            return Err(ClaimError::AlreadyExists);
        }

        verify_exact_token_deposit(&env, &sender, &token, amount)?;

        if has_any_record(&env, &claim_id) {
            return Err(ClaimError::AlreadyExists);
        }

        let key = DataKey::Claim(claim_id.clone());
        let deposit = ClaimDeposit {
            sender: sender.clone(),
            token: token.clone(),
            amount,
            claim_pubkey: claim_pubkey.clone(),
            expires_at,
            cancellable,
            status: ClaimStatus::Open,
        };

        increase_escrowed_balance(&env, &token, amount);

        let ttl_ledgers = compute_claim_ttl_ledgers(now, expires_at);
        env.storage().persistent().set(&key, &deposit);
        env.storage()
            .persistent()
            .extend_ttl(&key, ttl_ledgers / 2, ttl_ledgers);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("claim"), symbol_short!("created"), claim_id),
            (sender, token, amount, claim_pubkey, expires_at, cancellable),
        );

        Ok(())
    }

    /// Creates up to 25 Claim Links in a single atomic token transfer and sender auth.
    pub fn create_claim_batch(
        env: Env,
        sender: Address,
        token: Address,
        items: Vec<BatchClaimItem>,
    ) -> Result<(), ClaimError> {
        sender.require_auth();
        if Self::is_deposits_paused(env.clone()) {
            return Err(ClaimError::DepositsPaused);
        }
        if items.is_empty() {
            return Err(ClaimError::BatchEmpty);
        }
        if items.len() > MAX_BATCH_CLAIMS {
            return Err(ClaimError::BatchTooLarge);
        }

        let contract_addr = env.current_contract_address();
        if sender == contract_addr || token == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }

        let now = env.ledger().timestamp();
        let mut total_amount: i128 = 0;
        let len = items.len();
        for i in 0..len {
            let item = items.get_unchecked(i);
            validate_deposit_params(&env, item.amount, &item.claim_pubkey, now, item.expires_at)?;
            if has_any_record(&env, &item.claim_id) {
                return Err(ClaimError::AlreadyExists);
            }
            // Fail fast on duplicate claim_ids within the same batch before calling token.transfer.
            for j in (i + 1)..len {
                if items.get_unchecked(j).claim_id == item.claim_id {
                    return Err(ClaimError::AlreadyExists);
                }
            }
            total_amount = total_amount
                .checked_add(item.amount)
                .ok_or(ClaimError::Overflow)?;
        }

        verify_exact_token_deposit(&env, &sender, &token, total_amount)?;

        for item in items.iter() {
            if has_any_record(&env, &item.claim_id) {
                return Err(ClaimError::AlreadyExists);
            }
            let key = DataKey::Claim(item.claim_id.clone());
            let deposit = ClaimDeposit {
                sender: sender.clone(),
                token: token.clone(),
                amount: item.amount,
                claim_pubkey: item.claim_pubkey.clone(),
                expires_at: item.expires_at,
                cancellable: item.cancellable,
                status: ClaimStatus::Open,
            };
            let ttl_ledgers = compute_claim_ttl_ledgers(now, item.expires_at);
            env.storage().persistent().set(&key, &deposit);
            env.storage()
                .persistent()
                .extend_ttl(&key, ttl_ledgers / 2, ttl_ledgers);

            env.events().publish(
                (
                    symbol_short!("claim"),
                    symbol_short!("created"),
                    item.claim_id,
                ),
                (
                    sender.clone(),
                    token.clone(),
                    item.amount,
                    item.claim_pubkey,
                    item.expires_at,
                    item.cancellable,
                ),
            );
        }

        increase_escrowed_balance(&env, &token, total_amount);
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("claim"), symbol_short!("batch"), sender),
            (token, total_amount, items.len()),
        );
        Ok(())
    }

    /// Claims an open link with recipient-bound signature `"AW_CLAIM_V2:" || contract || claim_id || recipient`.
    pub fn claim(
        env: Env,
        claim_id: BytesN<32>,
        recipient: Address,
        signature: BytesN<64>,
    ) -> Result<(), ClaimError> {
        let contract_addr = env.current_contract_address();
        if recipient == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }

        let key = DataKey::Claim(claim_id.clone());
        let mut deposit: ClaimDeposit = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;

        if deposit.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }
        let now = env.ledger().timestamp();
        if now > deposit.expires_at {
            return Err(ClaimError::Expired);
        }

        let payload = build_claim_sign_payload(&env, &claim_id, &recipient);
        env.crypto()
            .ed25519_verify(&deposit.claim_pubkey, &payload, &signature);

        deposit.status = ClaimStatus::Claimed;
        decrease_escrowed_balance(&env, &deposit.token, deposit.amount);
        write_terminal_deposit(&env, &key, &deposit);

        transfer_and_verify_solvency(&env, &deposit.token, &recipient, deposit.amount)?;

        env.events().publish(
            (symbol_short!("claim"), symbol_short!("claimed"), claim_id),
            (deposit.sender, recipient, deposit.token, deposit.amount),
        );

        Ok(())
    }

    /// Permissionlessly refunds an expired claim back to its original sender.
    pub fn refund_expired(env: Env, claim_id: BytesN<32>) -> Result<(), ClaimError> {
        refund_claim_inner(&env, claim_id, None)
    }

    /// Permissionlessly refunds up to 25 expired claims back to their original senders.
    pub fn refund_expired_batch(env: Env, claim_ids: Vec<BytesN<32>>) -> Result<u32, ClaimError> {
        if claim_ids.is_empty() {
            return Err(ClaimError::BatchEmpty);
        }
        if claim_ids.len() > MAX_BATCH_CLAIMS {
            return Err(ClaimError::BatchTooLarge);
        }
        for claim_id in claim_ids.iter() {
            refund_claim_inner(&env, claim_id, None)?;
        }
        Ok(claim_ids.len())
    }

    /// Sender-authorized refund of an expired claim to an alternate `destination`.
    pub fn refund_expired_to(
        env: Env,
        claim_id: BytesN<32>,
        destination: Address,
    ) -> Result<(), ClaimError> {
        refund_claim_inner(&env, claim_id, Some(destination))
    }

    /// Sender-authorized early cancellation returning funds to sender.
    pub fn cancel_claim(env: Env, claim_id: BytesN<32>) -> Result<(), ClaimError> {
        cancel_claim_inner(&env, claim_id, None)
    }

    /// Sender-authorized early cancellation returning funds to `destination`.
    pub fn cancel_claim_to(
        env: Env,
        claim_id: BytesN<32>,
        destination: Address,
    ) -> Result<(), ClaimError> {
        cancel_claim_inner(&env, claim_id, Some(destination))
    }

    /// Extends expiration timestamp of an open claim (sender only, strictly monotonic `<= 30d`).
    pub fn extend_claim_expiry(
        env: Env,
        claim_id: BytesN<32>,
        new_expires_at: u64,
    ) -> Result<(), ClaimError> {
        let key = DataKey::Claim(claim_id.clone());
        let mut deposit: ClaimDeposit = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;
        if deposit.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }
        deposit.sender.require_auth();

        let now = env.ledger().timestamp();
        if new_expires_at <= deposit.expires_at || new_expires_at <= now {
            return Err(ClaimError::InvalidExpiry);
        }
        if new_expires_at - now > MAX_CLAIM_DURATION_SECS {
            return Err(ClaimError::DurationTooLong);
        }

        deposit.expires_at = new_expires_at;
        let ttl = compute_claim_ttl_ledgers(now, new_expires_at);
        env.storage().persistent().set(&key, &deposit);
        env.storage().persistent().extend_ttl(&key, ttl, ttl);
        env.storage().persistent().extend_ttl(
            &DataKey::EscrowedBalance(deposit.token),
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("claim"), symbol_short!("ext_exp"), claim_id),
            new_expires_at,
        );
        Ok(())
    }

    /// Permissionless TTL keeper for an open claim and its `EscrowedBalance`.
    pub fn extend_claim_ttl(env: Env, claim_id: BytesN<32>) -> Result<(), ClaimError> {
        let key = DataKey::Claim(claim_id);
        let deposit: ClaimDeposit = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;
        if deposit.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }

        let ttl = compute_claim_ttl_ledgers(env.ledger().timestamp(), deposit.expires_at);
        env.storage().persistent().extend_ttl(&key, ttl, ttl);
        env.storage().persistent().extend_ttl(
            &DataKey::EscrowedBalance(deposit.token),
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        extend_instance_ttl(&env);
        Ok(())
    }

    /// Reads state of a Claim Link deposit.
    pub fn get_claim(env: Env, claim_id: BytesN<32>) -> Option<ClaimDeposit> {
        env.storage().persistent().get(&DataKey::Claim(claim_id))
    }

    /// Creates a Community Drop paying `amount_per_claim` to up to `max_claims` (`1..=1_000`) recipients.
    #[allow(clippy::too_many_arguments)]
    pub fn create_drop(
        env: Env,
        drop_id: BytesN<32>,
        sender: Address,
        token: Address,
        amount_per_claim: i128,
        max_claims: u32,
        claim_pubkey: BytesN<32>,
        expires_at: u64,
        cancellable: bool,
    ) -> Result<(), ClaimError> {
        sender.require_auth();
        if Self::is_deposits_paused(env.clone()) {
            return Err(ClaimError::DepositsPaused);
        }

        let contract_addr = env.current_contract_address();
        if sender == contract_addr || token == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }
        if max_claims == 0 || max_claims > MAX_DROP_CLAIMS {
            return Err(ClaimError::InvalidMaxClaims);
        }
        let now = env.ledger().timestamp();
        validate_deposit_params(&env, amount_per_claim, &claim_pubkey, now, expires_at)?;

        let total_amount = amount_per_claim
            .checked_mul(max_claims as i128)
            .ok_or(ClaimError::Overflow)?;

        if has_any_record(&env, &drop_id) {
            return Err(ClaimError::AlreadyExists);
        }

        verify_exact_token_deposit(&env, &sender, &token, total_amount)?;

        if has_any_record(&env, &drop_id) {
            return Err(ClaimError::AlreadyExists);
        }

        let key = DataKey::Drop(drop_id.clone());
        let drop = MultiClaimDrop {
            sender: sender.clone(),
            token: token.clone(),
            amount_per_claim,
            max_claims,
            claimed_count: 0,
            claim_pubkey: claim_pubkey.clone(),
            expires_at,
            cancellable,
            status: ClaimStatus::Open,
        };

        increase_escrowed_balance(&env, &token, total_amount);

        let ttl_ledgers = compute_claim_ttl_ledgers(now, expires_at);
        let max_exp_key = DataKey::DropMaxExpiry(drop_id.clone());
        let max_expires_at = now.saturating_add(MAX_DROP_TOTAL_LIFETIME_SECS);
        env.storage().persistent().set(&key, &drop);
        env.storage()
            .persistent()
            .extend_ttl(&key, ttl_ledgers / 2, ttl_ledgers);
        env.storage()
            .persistent()
            .set(&max_exp_key, &max_expires_at);
        env.storage().persistent().extend_ttl(
            &max_exp_key,
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("drop"), symbol_short!("created"), drop_id),
            (
                sender,
                token,
                amount_per_claim,
                max_claims,
                claim_pubkey,
                expires_at,
                cancellable,
            ),
        );
        Ok(())
    }

    /// Claims one slot from an open Community Drop using a recipient-bound Ed25519 signature.
    pub fn claim_drop(
        env: Env,
        drop_id: BytesN<32>,
        recipient: Address,
        signature: BytesN<64>,
    ) -> Result<(), ClaimError> {
        let contract_addr = env.current_contract_address();
        if recipient == contract_addr {
            return Err(ClaimError::InvalidAddress);
        }

        let key = DataKey::Drop(drop_id.clone());
        let mut drop: MultiClaimDrop = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;

        if drop.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }
        let now = env.ledger().timestamp();
        if now > drop.expires_at {
            return Err(ClaimError::Expired);
        }
        if drop.claimed_count >= drop.max_claims {
            return Err(ClaimError::DropExhausted);
        }

        let receipt_key = DataKey::DropReceipt(drop_id.clone(), recipient.clone());
        if env.storage().persistent().has(&receipt_key) {
            return Err(ClaimError::AlreadyClaimedDrop);
        }

        let payload = build_claim_sign_payload(&env, &drop_id, &recipient);
        env.crypto()
            .ed25519_verify(&drop.claim_pubkey, &payload, &signature);

        drop.claimed_count = drop
            .claimed_count
            .checked_add(1)
            .ok_or(ClaimError::Overflow)?;
        if drop.claimed_count == drop.max_claims {
            drop.status = ClaimStatus::Claimed;
        }

        let ttl_ledgers = compute_claim_ttl_ledgers(now, drop.expires_at);
        env.storage().persistent().set(&receipt_key, &true);
        if drop.status == ClaimStatus::Claimed {
            env.storage().persistent().extend_ttl(
                &receipt_key,
                TERMINAL_TTL_LEDGERS / 2,
                TERMINAL_TTL_LEDGERS,
            );
            decrease_escrowed_balance(&env, &drop.token, drop.amount_per_claim);
            write_terminal_drop(&env, &key, &drop);
        } else {
            // Match EscrowedBalance max TTL so subsequent extend_drop_expiry calls do not push
            // active claimer receipts into archival before the drop completes.
            env.storage().persistent().extend_ttl(
                &receipt_key,
                ESCROWED_BALANCE_TTL_THRESHOLD,
                CLAIM_TTL_MAX_LEDGERS,
            );
            decrease_escrowed_balance(&env, &drop.token, drop.amount_per_claim);
            env.storage().persistent().set(&key, &drop);
            env.storage()
                .persistent()
                .extend_ttl(&key, ttl_ledgers / 2, ttl_ledgers);
            extend_instance_ttl(&env);
        }

        transfer_and_verify_solvency(&env, &drop.token, &recipient, drop.amount_per_claim)?;

        env.events().publish(
            (symbol_short!("drop"), symbol_short!("claimed"), drop_id),
            (
                recipient,
                drop.token,
                drop.amount_per_claim,
                drop.claimed_count,
            ),
        );
        Ok(())
    }

    /// Permissionlessly refunds unclaimed slots of an expired drop back to sender.
    pub fn refund_expired_drop(env: Env, drop_id: BytesN<32>) -> Result<(), ClaimError> {
        refund_drop_inner(&env, drop_id, None)
    }

    /// Sender-authorized refund of unclaimed slots of an expired drop to `destination`.
    pub fn refund_expired_drop_to(
        env: Env,
        drop_id: BytesN<32>,
        destination: Address,
    ) -> Result<(), ClaimError> {
        refund_drop_inner(&env, drop_id, Some(destination))
    }

    /// Sender-authorized early cancellation returning unclaimed drop slots to sender.
    pub fn cancel_drop(env: Env, drop_id: BytesN<32>) -> Result<(), ClaimError> {
        cancel_drop_inner(&env, drop_id, None)
    }

    /// Sender-authorized early cancellation returning unclaimed drop slots to `destination`.
    pub fn cancel_drop_to(
        env: Env,
        drop_id: BytesN<32>,
        destination: Address,
    ) -> Result<(), ClaimError> {
        cancel_drop_inner(&env, drop_id, Some(destination))
    }

    /// Extends expiration timestamp of an open drop (sender only, strictly monotonic `<= 30d`).
    pub fn extend_drop_expiry(
        env: Env,
        drop_id: BytesN<32>,
        new_expires_at: u64,
    ) -> Result<(), ClaimError> {
        let key = DataKey::Drop(drop_id.clone());
        let mut drop: MultiClaimDrop = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;
        if drop.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }
        drop.sender.require_auth();

        let now = env.ledger().timestamp();
        let max_exp_key = DataKey::DropMaxExpiry(drop_id.clone());
        let max_expires_at: u64 =
            env.storage()
                .persistent()
                .get(&max_exp_key)
                .unwrap_or_else(|| {
                    // Legacy pre-v3.2.0 drop fallback cap prevents indefinite extension
                    drop.expires_at
                        .saturating_add(15 * 86_400)
                        .min(now.saturating_add(MAX_CLAIM_DURATION_SECS))
                });
        validate_expiry_extension(now, drop.expires_at, new_expires_at, Some(max_expires_at))
            .map_err(map_math_err)?;

        drop.expires_at = new_expires_at;
        let ttl = compute_claim_ttl_ledgers(now, new_expires_at);
        env.storage().persistent().set(&key, &drop);
        env.storage().persistent().extend_ttl(&key, ttl, ttl);
        env.storage()
            .persistent()
            .set(&max_exp_key, &max_expires_at);
        env.storage().persistent().extend_ttl(
            &max_exp_key,
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        env.storage().persistent().extend_ttl(
            &DataKey::EscrowedBalance(drop.token),
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        extend_instance_ttl(&env);

        env.events().publish(
            (symbol_short!("drop"), symbol_short!("ext_exp"), drop_id),
            new_expires_at,
        );
        Ok(())
    }

    /// Permissionless TTL keeper for an open drop and its `EscrowedBalance`.
    pub fn extend_drop_ttl(env: Env, drop_id: BytesN<32>) -> Result<(), ClaimError> {
        let key = DataKey::Drop(drop_id);
        let drop: MultiClaimDrop = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(ClaimError::NotFound)?;
        if drop.status != ClaimStatus::Open {
            return Err(ClaimError::NotOpen);
        }

        let ttl = compute_claim_ttl_ledgers(env.ledger().timestamp(), drop.expires_at);
        env.storage().persistent().extend_ttl(&key, ttl, ttl);
        env.storage().persistent().extend_ttl(
            &DataKey::EscrowedBalance(drop.token),
            ESCROWED_BALANCE_TTL_THRESHOLD,
            CLAIM_TTL_MAX_LEDGERS,
        );
        extend_instance_ttl(&env);
        Ok(())
    }

    /// Reads state of a Multi-Claim Drop.
    pub fn get_drop(env: Env, drop_id: BytesN<32>) -> Option<MultiClaimDrop> {
        env.storage().persistent().get(&DataKey::Drop(drop_id))
    }

    /// Whether `recipient` has already claimed a slot from `drop_id`.
    pub fn has_claimed_drop(env: Env, drop_id: BytesN<32>, recipient: Address) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::DropReceipt(drop_id, recipient))
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use astrowallet_claim_escrow_math::{MAX_UPGRADE_DELAY_SECS, MIN_UPGRADE_DELAY_SECS};
    use ed25519_dalek::{Signer, SigningKey};
    use soroban_sdk::{
        contract, contractimpl,
        testutils::{Address as _, Ledger},
        token::{StellarAssetClient, TokenClient},
        Env, Map,
    };

    #[contract]
    pub struct FeeOnTransferMockToken;

    #[contractimpl]
    impl FeeOnTransferMockToken {
        pub fn mint(env: Env, to: Address, amount: i128) {
            let mut balances: Map<Address, i128> = env
                .storage()
                .instance()
                .get(&symbol_short!("BAL"))
                .unwrap_or(Map::new(&env));
            let cur = balances.get(to.clone()).unwrap_or(0);
            balances.set(to, cur + amount);
            env.storage()
                .instance()
                .set(&symbol_short!("BAL"), &balances);
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            let balances: Map<Address, i128> = env
                .storage()
                .instance()
                .get(&symbol_short!("BAL"))
                .unwrap_or(Map::new(&env));
            balances.get(id).unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let mut balances: Map<Address, i128> = env
                .storage()
                .instance()
                .get(&symbol_short!("BAL"))
                .unwrap_or(Map::new(&env));
            let from_bal = balances.get(from.clone()).unwrap_or(0);
            assert!(from_bal >= amount);
            let fee = (amount / 100).max(1);
            let net = amount - fee;
            balances.set(from, from_bal - amount);
            let to_bal = balances.get(to.clone()).unwrap_or(0);
            balances.set(to, to_bal + net);
            env.storage()
                .instance()
                .set(&symbol_short!("BAL"), &balances);
        }
    }

    fn sign_claim_for_recipient(
        env: &Env,
        escrow_id: &Address,
        claim_id: &BytesN<32>,
        recipient: &Address,
        signing_key: &SigningKey,
    ) -> BytesN<64> {
        let mut payload = Bytes::from_slice(env, b"AW_CLAIM_V2:");
        payload.append(&escrow_id.to_xdr(env));
        payload.append(&claim_id.clone().into());
        payload.append(&recipient.to_xdr(env));

        let mut raw = [0u8; 256];
        let len = payload.len() as usize;
        assert!(len <= raw.len());
        payload.copy_into_slice(&mut raw[..len]);

        let sig = signing_key.sign(&raw[..len]);
        BytesN::from_array(env, &sig.to_bytes())
    }

    #[test]
    fn test_create_and_claim_with_valid_ed25519_signature() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &500);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[1u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &250,
            &claim_pubkey,
            &2_000,
            &true,
        );
        assert_eq!(token.balance(&sender), 250);
        assert_eq!(token.balance(&escrow_id), 250);
        assert_eq!(client.get_escrowed_balance(&token_id), 250);

        let sig = sign_claim_for_recipient(&env, &escrow_id, &claim_id, &recipient, &signing_key);
        client.claim(&claim_id, &recipient, &sig);

        assert_eq!(token.balance(&recipient), 250);
        assert_eq!(token.balance(&escrow_id), 0);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);

        let stored = client.get_claim(&claim_id).expect("claim must exist");
        assert_eq!(stored.status, ClaimStatus::Claimed);

        let double = client.try_claim(&claim_id, &recipient, &sig);
        assert_eq!(double, Err(Ok(ClaimError::NotOpen)));
    }

    #[test]
    #[should_panic]
    fn test_frontrun_recipient_substitution_is_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let attacker = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        StellarAssetClient::new(&env, &token_id).mint(&sender, &200);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[11u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[2u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &200,
            &claim_pubkey,
            &2_000,
            &true,
        );

        let sig_for_recipient =
            sign_claim_for_recipient(&env, &escrow_id, &claim_id, &recipient, &signing_key);
        client.claim(&claim_id, &attacker, &sig_for_recipient);
    }

    #[test]
    fn test_expiry_and_refund_guards() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let token = TokenClient::new(&env, &token_id);
        StellarAssetClient::new(&env, &token_id).mint(&sender, &300);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[5u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[3u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &300,
            &claim_pubkey,
            &1_500,
            &true,
        );
        assert_eq!(token.balance(&sender), 0);

        assert_eq!(
            client.try_refund_expired(&claim_id),
            Err(Ok(ClaimError::NotExpiredYet))
        );

        env.ledger().with_mut(|li| {
            li.timestamp = 1_501;
        });

        let sig = sign_claim_for_recipient(&env, &escrow_id, &claim_id, &recipient, &signing_key);
        assert_eq!(
            client.try_claim(&claim_id, &recipient, &sig),
            Err(Ok(ClaimError::Expired))
        );

        client.refund_expired(&claim_id);
        assert_eq!(token.balance(&sender), 300);
        assert_eq!(token.balance(&escrow_id), 0);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
        assert_eq!(
            client.try_refund_expired(&claim_id),
            Err(Ok(ClaimError::NotOpen))
        );

        let stored = client.get_claim(&claim_id).expect("claim must exist");
        assert_eq!(stored.status, ClaimStatus::Refunded);
    }

    #[test]
    fn test_cancel_claim_early_and_validation_errors() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let token = TokenClient::new(&env, &token_id);
        StellarAssetClient::new(&env, &token_id).mint(&sender, &400);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[12u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[4u8; 32]);

        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &token_id,
                &0,
                &claim_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::InvalidAmount))
        );
        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &token_id,
                &100,
                &claim_pubkey,
                &1_000,
                &true
            ),
            Err(Ok(ClaimError::InvalidExpiry))
        );
        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &token_id,
                &100,
                &claim_pubkey,
                &(1_000 + MAX_CLAIM_DURATION_SECS + 1),
                &true
            ),
            Err(Ok(ClaimError::DurationTooLong))
        );
        assert_eq!(
            client.try_refund_expired(&claim_id),
            Err(Ok(ClaimError::NotFound))
        );

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &400,
            &claim_pubkey,
            &5_000,
            &true,
        );
        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &token_id,
                &400,
                &claim_pubkey,
                &5_000,
                &true
            ),
            Err(Ok(ClaimError::AlreadyExists))
        );

        client.cancel_claim(&claim_id);
        assert_eq!(token.balance(&sender), 400);
        assert_eq!(token.balance(&escrow_id), 0);
        let stored = client.get_claim(&claim_id).expect("claim must exist");
        assert_eq!(stored.status, ClaimStatus::Cancelled);

        let sig = sign_claim_for_recipient(&env, &escrow_id, &claim_id, &recipient, &signing_key);
        assert_eq!(
            client.try_claim(&claim_id, &recipient, &sig),
            Err(Ok(ClaimError::NotOpen))
        );
    }

    #[test]
    #[should_panic]
    fn test_create_claim_requires_real_sender_auth() {
        let env = Env::default();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let sender = Address::generate(&env);
        let token_id = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[19u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[9u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &100,
            &claim_pubkey,
            &2_000,
            &true,
        );
    }

    #[test]
    fn test_cross_language_payload_encoding_vector() {
        let env = Env::default();
        let escrow_id = Address::from_str(
            &env,
            "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4",
        );
        let recipient = Address::from_str(
            &env,
            "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF",
        );
        let claim_id = BytesN::from_array(&env, &[1u8; 32]);

        let mut payload = Bytes::from_slice(&env, b"AW_CLAIM_V2:");
        payload.append(&escrow_id.to_xdr(&env));
        payload.append(&claim_id.into());
        payload.append(&recipient.to_xdr(&env));

        assert_eq!(payload.len(), 128);
        let mut buf = [0u8; 128];
        payload.copy_into_slice(&mut buf);
        assert_eq!(&buf[0..12], b"AW_CLAIM_V2:");
        assert_eq!(&buf[12..20], &[0, 0, 0, 18, 0, 0, 0, 1]);
        assert_eq!(&buf[20..52], &[0u8; 32]);
        assert_eq!(&buf[52..84], &[1u8; 32]);
        assert_eq!(&buf[84..92], &[0, 0, 0, 18, 0, 0, 0, 0]);
        assert_eq!(&buf[92..128], &[0u8; 36]);
    }

    #[test]
    fn test_rejects_fee_on_transfer_zero_claim_key_and_self_addresses() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let sender = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let fot_id = env.register(FeeOnTransferMockToken, ());
        let fot_client = FeeOnTransferMockTokenClient::new(&env, &fot_id);
        fot_client.mint(&sender, &1_000);

        let signing_key = SigningKey::from_bytes(&[21u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let zero_key = BytesN::from_array(&env, &[0u8; 32]);
        let claim_id = BytesN::from_array(&env, &[10u8; 32]);

        assert_eq!(
            client.try_create_claim(&claim_id, &sender, &fot_id, &1_000, &zero_key, &2_000, &true),
            Err(Ok(ClaimError::InvalidClaimKey))
        );
        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &escrow_id,
                &1_000,
                &claim_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::InvalidAddress))
        );
        assert_eq!(
            client.try_create_claim(
                &claim_id,
                &sender,
                &fot_id,
                &1_000,
                &claim_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::UnsupportedTokenBehavior))
        );
    }

    #[test]
    fn test_non_cancellable_claim_refund_to_and_extend_ttl() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let alt_dest = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let token = TokenClient::new(&env, &token_id);
        StellarAssetClient::new(&env, &token_id).mint(&sender, &600);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[33u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[11u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &600,
            &claim_pubkey,
            &2_000,
            &false,
        );

        assert_eq!(
            client.try_cancel_claim(&claim_id),
            Err(Ok(ClaimError::NotCancellable))
        );

        client.extend_claim_ttl(&claim_id);

        env.ledger().with_mut(|li| {
            li.timestamp = 2_001;
        });
        client.refund_expired_to(&claim_id, &alt_dest);
        assert_eq!(token.balance(&alt_dest), 600);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
        assert_eq!(
            client.try_extend_claim_ttl(&claim_id),
            Err(Ok(ClaimError::NotOpen))
        );
    }

    #[test]
    fn test_guardian_pause_only_deposits_and_rescue_excess_safety() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let treasury = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian.clone()),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        assert_eq!(
            client.try_init(&guardian),
            Err(Ok(ClaimError::AlreadyInitialized))
        );

        let signing_key = SigningKey::from_bytes(&[44u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_1 = BytesN::from_array(&env, &[12u8; 32]);
        let claim_2 = BytesN::from_array(&env, &[13u8; 32]);

        client.create_claim(
            &claim_1,
            &sender,
            &token_id,
            &400,
            &claim_pubkey,
            &2_000,
            &true,
        );

        // Stray tokens sent directly to escrow contract
        sac.mint(&escrow_id, &150);

        // Guardian cannot rescue escrowed funds
        assert_eq!(
            client.try_rescue_excess(&token_id, &treasury, &200),
            Err(Ok(ClaimError::InsufficientExcess))
        );
        // Guardian can rescue strictly the 150 excess
        client.rescue_excess(&token_id, &treasury, &150);
        assert_eq!(token.balance(&treasury), 150);
        assert_eq!(token.balance(&escrow_id), 400);

        // Pausing blocks new deposits only, while existing claim remains claimable
        client.set_deposits_paused(&true);
        assert!(client.is_deposits_paused());
        assert_eq!(
            client.try_create_claim(
                &claim_2,
                &sender,
                &token_id,
                &100,
                &claim_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::DepositsPaused))
        );

        let sig = sign_claim_for_recipient(&env, &escrow_id, &claim_1, &recipient, &signing_key);
        client.claim(&claim_1, &recipient, &sig);
        assert_eq!(token.balance(&recipient), 400);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
    }

    #[test]
    fn test_claim_and_cancel_require_real_auth_without_mocking() {
        let env = Env::default();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let treasury = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        assert!(client.try_init(&guardian).is_err());

        let signing_key = SigningKey::from_bytes(&[55u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let gasless_claim_id = BytesN::from_array(&env, &[14u8; 32]);
        let auth_claim_id = BytesN::from_array(&env, &[15u8; 32]);

        env.as_contract(&escrow_id, || {
            env.storage().instance().set(&DataKey::Guardian, &guardian);
            env.storage()
                .instance()
                .set(&DataKey::DepositsPaused, &false);
            env.storage().persistent().set(
                &DataKey::Claim(gasless_claim_id.clone()),
                &ClaimDeposit {
                    sender: sender.clone(),
                    token: token_id.clone(),
                    amount: 250,
                    claim_pubkey: claim_pubkey.clone(),
                    expires_at: 2_000,
                    cancellable: true,
                    status: ClaimStatus::Open,
                },
            );
            env.storage().persistent().set(
                &DataKey::Claim(auth_claim_id.clone()),
                &ClaimDeposit {
                    sender: sender.clone(),
                    token: token_id.clone(),
                    amount: 250,
                    claim_pubkey: claim_pubkey.clone(),
                    expires_at: 2_000,
                    cancellable: true,
                    status: ClaimStatus::Open,
                },
            );
            env.storage()
                .persistent()
                .set(&DataKey::EscrowedBalance(token_id.clone()), &500_i128);
        });

        // Privileged governance and sender recovery paths still require real Soroban auth
        assert!(client.try_cancel_claim(&auth_claim_id).is_err());
        assert!(client.try_set_deposits_paused(&true).is_err());
        assert!(client.try_rescue_excess(&token_id, &treasury, &10).is_err());
        assert!(client.try_propose_guardian(&treasury).is_err());
        assert!(client.try_lock_upgrades().is_err());

        env.ledger().with_mut(|li| {
            li.timestamp = 2_001;
        });
        assert!(client
            .try_refund_expired_to(&auth_claim_id, &treasury)
            .is_err());

        // Pending guardian acceptance also fails without pending guardian auth
        env.as_contract(&escrow_id, || {
            env.storage()
                .instance()
                .set(&DataKey::PendingGuardian, &treasury);
        });
        assert!(client.try_accept_guardian().is_err());

        // Gasless claim succeeds without recipient Soroban auth when Ed25519 signature binds recipient
        env.ledger().with_mut(|li| {
            li.timestamp = 1_500;
        });
        // Seed escrow token balance via mock auth on SAC only, then invoke claim without mocking
        let token = TokenClient::new(&env, &token_id);
        let sac = StellarAssetClient::new(&env, &token_id);
        // Seed full escrowed balance (2 open claims x 250 = 500) so v3.2.0 solvency guard passes.
        env.mock_all_auths();
        sac.mint(&escrow_id, &500);
        // Drop mock_all_auths by clearing mocks via empty auths
        env.set_auths(&[]);

        let valid_sig = sign_claim_for_recipient(
            &env,
            &escrow_id,
            &gasless_claim_id,
            &recipient,
            &signing_key,
        );
        client.claim(&gasless_claim_id, &recipient, &valid_sig);
        assert_eq!(token.balance(&recipient), 250);
    }

    #[test]
    fn test_constructor_initializes_guardian_atomically() {
        let env = Env::default();
        env.mock_all_auths();

        let guardian = Address::generate(&env);
        let attacker = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian.clone()),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        assert!(!client.is_deposits_paused());
        assert_eq!(
            client.try_init(&attacker),
            Err(Ok(ClaimError::AlreadyInitialized))
        );

        client.set_deposits_paused(&true);
        assert!(client.is_deposits_paused());
    }

    #[test]
    fn test_red_team_boundary_and_rescue_invariants() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let treasury = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[77u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let zero_pubkey = BytesN::from_array(&env, &[0u8; 32]);

        // Reject zero pubkey, contract-as-sender, and excessive duration without leaking ReentrancyLock
        let bad_id = BytesN::from_array(&env, &[91u8; 32]);
        assert_eq!(
            client.try_create_claim(
                &bad_id,
                &sender,
                &token_id,
                &100,
                &zero_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::InvalidClaimKey))
        );
        assert_eq!(
            client.try_create_claim(
                &bad_id,
                &escrow_id,
                &token_id,
                &100,
                &claim_pubkey,
                &2_000,
                &true
            ),
            Err(Ok(ClaimError::InvalidAddress))
        );
        assert_eq!(
            client.try_create_claim(
                &bad_id,
                &sender,
                &token_id,
                &100,
                &claim_pubkey,
                &(1_000 + MAX_CLAIM_DURATION_SECS + 1),
                &true
            ),
            Err(Ok(ClaimError::DurationTooLong))
        );

        let claim_at_boundary = BytesN::from_array(&env, &[92u8; 32]);
        let claim_past_boundary = BytesN::from_array(&env, &[93u8; 32]);
        client.create_claim(
            &claim_at_boundary,
            &sender,
            &token_id,
            &200,
            &claim_pubkey,
            &2_000,
            &true,
        );
        client.create_claim(
            &claim_past_boundary,
            &sender,
            &token_id,
            &250,
            &claim_pubkey,
            &2_000,
            &false,
        );

        // Stray direct transfer of 50 tokens: rescue_excess cannot touch 1 stroop of escrowed 450
        token.transfer(&sender, &escrow_id, &50);
        assert_eq!(
            client.try_rescue_excess(&token_id, &treasury, &51),
            Err(Ok(ClaimError::InsufficientExcess))
        );
        client.rescue_excess(&token_id, &treasury, &50);
        assert_eq!(token.balance(&treasury), 50);
        assert_eq!(
            client.try_rescue_excess(&token_id, &treasury, &1),
            Err(Ok(ClaimError::InsufficientExcess))
        );

        // Exact boundary timestamp now == expires_at: claim allowed, refund_expired still blocked
        env.ledger().with_mut(|li| {
            li.timestamp = 2_000;
        });
        assert_eq!(
            client.try_refund_expired(&claim_at_boundary),
            Err(Ok(ClaimError::NotExpiredYet))
        );
        let sig_boundary = sign_claim_for_recipient(
            &env,
            &escrow_id,
            &claim_at_boundary,
            &recipient,
            &signing_key,
        );
        client.claim(&claim_at_boundary, &recipient, &sig_boundary);
        assert_eq!(token.balance(&recipient), 200);

        // Past boundary now == expires_at + 1: claim rejected Expired, refund_expired returns to sender
        env.ledger().with_mut(|li| {
            li.timestamp = 2_001;
        });
        let sig_past = sign_claim_for_recipient(
            &env,
            &escrow_id,
            &claim_past_boundary,
            &recipient,
            &signing_key,
        );
        assert_eq!(
            client.try_claim(&claim_past_boundary, &recipient, &sig_past),
            Err(Ok(ClaimError::Expired))
        );
        client.refund_expired(&claim_past_boundary);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
        assert_eq!(token.balance(&escrow_id), 0);
    }

    #[test]
    fn test_constructor_none_blocks_guardian_takeover_and_cancel_claim_to() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let attacker = Address::generate(&env);
        let sender = Address::generate(&env);
        let alt_dest = Address::generate(&env);

        let token_contract = env.register_stellar_asset_contract_v2(admin);
        let token_id = token_contract.address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &500);

        // Deploying with None::<Address> permanently seals init() against post-deploy takeover
        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        assert_eq!(
            client.try_set_deposits_paused(&true),
            Err(Ok(ClaimError::NotInitialized))
        );
        assert_eq!(
            client.try_init(&attacker),
            Err(Ok(ClaimError::AlreadyInitialized))
        );

        let signing_key = SigningKey::from_bytes(&[88u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let cancellable_id = BytesN::from_array(&env, &[94u8; 32]);
        let locked_id = BytesN::from_array(&env, &[95u8; 32]);

        client.create_claim(
            &cancellable_id,
            &sender,
            &token_id,
            &300,
            &claim_pubkey,
            &2_000,
            &true,
        );
        client.create_claim(
            &locked_id,
            &sender,
            &token_id,
            &200,
            &claim_pubkey,
            &2_000,
            &false,
        );

        assert_eq!(
            client.try_cancel_claim_to(&cancellable_id, &escrow_id),
            Err(Ok(ClaimError::InvalidAddress))
        );
        assert_eq!(
            client.try_cancel_claim_to(&locked_id, &alt_dest),
            Err(Ok(ClaimError::NotCancellable))
        );

        client.cancel_claim_to(&cancellable_id, &alt_dest);
        assert_eq!(token.balance(&alt_dest), 300);
        assert_eq!(client.get_escrowed_balance(&token_id), 200);
        assert_eq!(
            client.try_cancel_claim_to(&cancellable_id, &alt_dest),
            Err(Ok(ClaimError::NotOpen))
        );
    }

    #[test]
    #[should_panic]
    fn test_cancel_claim_to_requires_sender_auth() {
        let env = Env::default();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let alt_dest = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let signing_key = SigningKey::from_bytes(&[89u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[96u8; 32]);

        env.as_contract(&escrow_id, || {
            env.storage().persistent().set(
                &DataKey::Claim(claim_id.clone()),
                &ClaimDeposit {
                    sender: sender.clone(),
                    token: token_id.clone(),
                    amount: 100,
                    claim_pubkey,
                    expires_at: 2_000,
                    cancellable: true,
                    status: ClaimStatus::Open,
                },
            );
            env.storage()
                .persistent()
                .set(&DataKey::EscrowedBalance(token_id), &100_i128);
        });

        client.cancel_claim_to(&claim_id, &alt_dest);
    }

    #[test]
    fn test_instance_and_escrowed_balance_ttl_always_outlive_max_duration_claim() {
        let max_claim_ttl = compute_claim_ttl_ledgers(1_000, 1_000 + MAX_CLAIM_DURATION_SECS);
        assert!(
            INSTANCE_TTL_EXTEND_TO >= max_claim_ttl,
            "INSTANCE_TTL_EXTEND_TO ({}) must be >= max claim TTL ({})",
            INSTANCE_TTL_EXTEND_TO,
            max_claim_ttl
        );
        assert!(
            INSTANCE_TTL_THRESHOLD >= max_claim_ttl,
            "INSTANCE_TTL_THRESHOLD ({}) must be >= max claim TTL ({})",
            INSTANCE_TTL_THRESHOLD,
            max_claim_ttl
        );
        assert!(
            ESCROWED_BALANCE_TTL_THRESHOLD >= max_claim_ttl,
            "ESCROWED_BALANCE_TTL_THRESHOLD ({}) must be >= max claim TTL ({})",
            ESCROWED_BALANCE_TTL_THRESHOLD,
            max_claim_ttl
        );

        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.sequence_number = 100;
            li.max_entry_ttl = 3_110_400;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let token_id = env
            .register_stellar_asset_contract_v2(admin.clone())
            .address();
        let token_admin = token::StellarAssetClient::new(&env, &token_id);
        let token = token::Client::new(&env, &token_id);
        token_admin.mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (Some(admin),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);
        let signing_key = SigningKey::from_bytes(&[77u8; 32]);
        let claim_pubkey = BytesN::from_array(&env, &signing_key.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[77u8; 32]);

        client.create_claim(
            &claim_id,
            &sender,
            &token_id,
            &500,
            &claim_pubkey,
            &(1_000 + MAX_CLAIM_DURATION_SECS),
            &false,
        );
        assert_eq!(token.balance(&escrow_id), 500);

        // Verify explicit TTLs on ClaimEscrow instance, EscrowedBalance, and Claim exceed 864_000 ledgers
        use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
        env.as_contract(&escrow_id, || {
            let inst_ttl = env.storage().instance().get_ttl();
            let esc_ttl = env
                .storage()
                .persistent()
                .get_ttl(&DataKey::EscrowedBalance(token_id.clone()));
            let claim_ttl = env
                .storage()
                .persistent()
                .get_ttl(&DataKey::Claim(claim_id.clone()));
            assert!(
                inst_ttl >= max_claim_ttl,
                "inst_ttl={inst_ttl} < {max_claim_ttl}"
            );
            assert!(
                esc_ttl >= max_claim_ttl,
                "esc_ttl={esc_ttl} < {max_claim_ttl}"
            );
            assert!(
                claim_ttl >= max_claim_ttl,
                "claim_ttl={claim_ttl} < {max_claim_ttl}"
            );
        });

        // Advance past old 30d instance TTL (864_000 ledgers) and past expiry timestamp:
        // ClaimEscrow's own instance, EscrowedBalance, and Claim entries must all still be live.
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000 + MAX_CLAIM_DURATION_SECS + 1;
            li.sequence_number = 100 + 864_001;
        });

        assert_eq!(client.get_escrowed_balance(&token_id), 500);
        assert_eq!(client.get_claim(&claim_id).unwrap().amount, 500);
        assert!(!client.is_deposits_paused());
    }

    #[test]
    fn test_two_step_guardian_rotation_and_upgrade_lock() {
        let env = Env::default();
        env.mock_all_auths();

        let guardian_1 = Address::generate(&env);
        let guardian_2 = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian_1.clone()),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        assert_eq!(client.version(), 3);
        assert_eq!(client.get_guardian(), Some(guardian_1.clone()));
        assert_eq!(client.get_pending_guardian(), None);
        assert!(!client.is_upgrades_locked());
        assert_eq!(client.get_upgrade_delay(), DEFAULT_UPGRADE_DELAY_SECS);
        assert_eq!(client.get_pending_upgrade(), None);

        // Propose, cancel, and re-propose guardian rotation in two explicit steps
        assert_eq!(
            client.try_accept_guardian(),
            Err(Ok(ClaimError::NoPendingGuardian))
        );
        assert_eq!(
            client.try_cancel_guardian(),
            Err(Ok(ClaimError::NoPendingGuardian))
        );
        assert_eq!(
            client.try_propose_guardian(&escrow_id),
            Err(Ok(ClaimError::InvalidAddress))
        );

        client.propose_guardian(&guardian_2);
        assert_eq!(client.get_pending_guardian(), Some(guardian_2.clone()));
        client.cancel_guardian();
        assert_eq!(client.get_pending_guardian(), None);

        client.propose_guardian(&guardian_2);
        assert_eq!(client.get_pending_guardian(), Some(guardian_2.clone()));
        assert_eq!(client.get_guardian(), Some(guardian_1));

        client.accept_guardian();
        assert_eq!(client.get_guardian(), Some(guardian_2));
        assert_eq!(client.get_pending_guardian(), None);

        // Validate 48h mandatory upgrade timelock, delay bounds, and cancellation
        env.ledger().with_mut(|li| {
            li.timestamp = 10_000;
        });
        assert_eq!(
            client.try_set_upgrade_delay(&(MIN_UPGRADE_DELAY_SECS - 1)),
            Err(Ok(ClaimError::InvalidUpgradeDelay))
        );
        client.set_upgrade_delay(&(72 * 3_600));
        assert_eq!(client.get_upgrade_delay(), 72 * 3_600);

        let zero_wasm = BytesN::from_array(&env, &[0u8; 32]);
        assert_eq!(
            client.try_propose_upgrade(&zero_wasm),
            Err(Ok(ClaimError::InvalidUpgradeHash))
        );
        assert_eq!(
            client.try_execute_upgrade(),
            Err(Ok(ClaimError::NoPendingUpgrade))
        );

        let dummy_wasm = BytesN::from_array(&env, &[9u8; 32]);
        let proposed = client.propose_upgrade(&dummy_wasm);
        assert_eq!(proposed.execute_after, 10_000 + 72 * 3_600);
        assert_eq!(client.get_pending_upgrade(), Some(proposed));

        // Cannot execute before timelock expires
        env.ledger().with_mut(|li| {
            li.timestamp = 10_000 + 72 * 3_600 - 1;
        });
        assert_eq!(
            client.try_execute_upgrade(),
            Err(Ok(ClaimError::UpgradeTimelockActive))
        );

        // Can cancel and re-propose, and lock_upgrades clears any pending upgrade
        client.cancel_upgrade();
        assert_eq!(client.get_pending_upgrade(), None);
        client.propose_upgrade(&dummy_wasm);
        assert!(client.get_pending_upgrade().is_some());

        // New guardian can pause and irreversibly lock upgrades
        client.set_deposits_paused(&true);
        assert!(client.is_deposits_paused());

        client.lock_upgrades();
        assert!(client.is_upgrades_locked());
        assert_eq!(client.get_pending_upgrade(), None);
        assert_eq!(
            client.try_propose_upgrade(&dummy_wasm),
            Err(Ok(ClaimError::UpgradesLocked))
        );
        assert_eq!(
            client.try_execute_upgrade(),
            Err(Ok(ClaimError::UpgradesLocked))
        );
    }

    #[test]
    fn test_cross_namespace_uniqueness_expiry_extension_batch_refund_and_extend_ttl() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.sequence_number = 500;
            li.max_entry_ttl = 3_110_400;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &2_000);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[55u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let shared_id = BytesN::from_array(&env, &[66u8; 32]);
        let id_2 = BytesN::from_array(&env, &[67u8; 32]);
        let drop_id = BytesN::from_array(&env, &[68u8; 32]);

        client.create_claim(&shared_id, &sender, &token_id, &200, &pk, &2_000, &true);

        // Cross-namespace collision: Drop cannot reuse an existing Claim ID (and vice versa)
        assert_eq!(
            client.try_create_drop(&shared_id, &sender, &token_id, &100, &2, &pk, &2_000, &true),
            Err(Ok(ClaimError::AlreadyExists))
        );
        client.create_drop(&drop_id, &sender, &token_id, &100, &2, &pk, &2_000, &true);
        assert_eq!(
            client.try_create_claim(&drop_id, &sender, &token_id, &100, &pk, &2_000, &true),
            Err(Ok(ClaimError::AlreadyExists))
        );

        // Expiry extension: rejects shortening or >30d, allows monotonic extension
        assert_eq!(
            client.try_extend_claim_expiry(&shared_id, &1_999),
            Err(Ok(ClaimError::InvalidExpiry))
        );
        assert_eq!(
            client.try_extend_claim_expiry(&shared_id, &(1_000 + MAX_CLAIM_DURATION_SECS + 1)),
            Err(Ok(ClaimError::DurationTooLong))
        );
        client.extend_claim_expiry(&shared_id, &3_500);
        assert_eq!(client.get_claim(&shared_id).unwrap().expires_at, 3_500);

        client.extend_drop_expiry(&drop_id, &4_000);
        assert_eq!(client.get_drop(&drop_id).unwrap().expires_at, 4_000);

        // Standalone keeper extend_ttl works with active tokens and empty vec
        let mut toks = Vec::new(&env);
        toks.push_back(token_id.clone());
        client.extend_ttl(&toks);
        client.extend_ttl(&Vec::new(&env));

        // Create second claim expiring at 2_500; advance to 3_600 so both claims are expired,
        // while drop (extended to 4_000) is still claimable!
        client.create_claim(&id_2, &sender, &token_id, &300, &pk, &2_500, &false);
        env.ledger().with_mut(|li| {
            li.timestamp = 3_600;
        });

        let drop_sig = sign_claim_for_recipient(&env, &escrow_id, &drop_id, &recipient, &sk);
        client.claim_drop(&drop_id, &recipient, &drop_sig);
        assert_eq!(token.balance(&recipient), 100);

        let mut expired_batch = Vec::new(&env);
        expired_batch.push_back(shared_id.clone());
        expired_batch.push_back(id_2.clone());
        let count = client.refund_expired_batch(&expired_batch);
        assert_eq!(count, 2);
        assert_eq!(
            client.get_claim(&shared_id).unwrap().status,
            ClaimStatus::Refunded
        );
        assert_eq!(
            client.get_claim(&id_2).unwrap().status,
            ClaimStatus::Refunded
        );
        assert_eq!(client.get_escrowed_balance(&token_id), 100);
    }

    #[test]
    fn test_create_claim_batch_atomic_and_duplicate_rejection() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient_a = Address::generate(&env);
        let recipient_b = Address::generate(&env);

        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let empty_items: Vec<BatchClaimItem> = Vec::new(&env);
        assert_eq!(
            client.try_create_claim_batch(&sender, &token_id, &empty_items),
            Err(Ok(ClaimError::BatchEmpty))
        );

        let sk_a = SigningKey::from_bytes(&[101u8; 32]);
        let sk_b = SigningKey::from_bytes(&[102u8; 32]);
        let pk_a = BytesN::from_array(&env, &sk_a.verifying_key().to_bytes());
        let pk_b = BytesN::from_array(&env, &sk_b.verifying_key().to_bytes());
        let id_a = BytesN::from_array(&env, &[201u8; 32]);
        let id_b = BytesN::from_array(&env, &[202u8; 32]);

        // Duplicate claim_id inside the same batch must revert atomically with zero token transfer
        let mut dup_items = Vec::new(&env);
        dup_items.push_back(BatchClaimItem {
            claim_id: id_a.clone(),
            amount: 150,
            claim_pubkey: pk_a.clone(),
            expires_at: 2_000,
            cancellable: true,
        });
        dup_items.push_back(BatchClaimItem {
            claim_id: id_a.clone(),
            amount: 250,
            claim_pubkey: pk_b.clone(),
            expires_at: 2_000,
            cancellable: true,
        });
        assert_eq!(
            client.try_create_claim_batch(&sender, &token_id, &dup_items),
            Err(Ok(ClaimError::AlreadyExists))
        );
        assert_eq!(token.balance(&sender), 1_000);
        assert_eq!(token.balance(&escrow_id), 0);

        // Valid batch transfers sum once and creates both claims atomically
        let mut items = Vec::new(&env);
        items.push_back(BatchClaimItem {
            claim_id: id_a.clone(),
            amount: 300,
            claim_pubkey: pk_a,
            expires_at: 2_000,
            cancellable: true,
        });
        items.push_back(BatchClaimItem {
            claim_id: id_b.clone(),
            amount: 450,
            claim_pubkey: pk_b,
            expires_at: 2_500,
            cancellable: false,
        });
        client.create_claim_batch(&sender, &token_id, &items);

        assert_eq!(token.balance(&sender), 250);
        assert_eq!(token.balance(&escrow_id), 750);
        assert_eq!(client.get_escrowed_balance(&token_id), 750);

        let sig_a = sign_claim_for_recipient(&env, &escrow_id, &id_a, &recipient_a, &sk_a);
        let sig_b = sign_claim_for_recipient(&env, &escrow_id, &id_b, &recipient_b, &sk_b);
        client.claim(&id_a, &recipient_a, &sig_a);
        client.claim(&id_b, &recipient_b, &sig_b);

        assert_eq!(token.balance(&recipient_a), 300);
        assert_eq!(token.balance(&recipient_b), 450);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
    }

    #[test]
    fn test_multi_claim_drop_lifecycle_double_claim_and_partial_refund() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let r1 = Address::generate(&env);
        let r2 = Address::generate(&env);
        let r3 = Address::generate(&env);

        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        let sac = StellarAssetClient::new(&env, &token_id);
        let token = TokenClient::new(&env, &token_id);
        sac.mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[123u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let drop_id = BytesN::from_array(&env, &[210u8; 32]);

        // Reject invalid max_claims = 0
        assert_eq!(
            client.try_create_drop(&drop_id, &sender, &token_id, &100, &0, &pk, &2_000, &true),
            Err(Ok(ClaimError::InvalidMaxClaims))
        );

        // Create drop: 100 tokens x 3 slots = 300 total escrowed
        client.create_drop(&drop_id, &sender, &token_id, &100, &3, &pk, &2_000, &true);
        assert_eq!(token.balance(&sender), 700);
        assert_eq!(token.balance(&escrow_id), 300);
        assert_eq!(client.get_escrowed_balance(&token_id), 300);

        let sig1 = sign_claim_for_recipient(&env, &escrow_id, &drop_id, &r1, &sk);
        client.claim_drop(&drop_id, &r1, &sig1);
        assert_eq!(token.balance(&r1), 100);
        assert!(client.has_claimed_drop(&drop_id, &r1));
        assert!(!client.has_claimed_drop(&drop_id, &r2));
        assert_eq!(client.get_escrowed_balance(&token_id), 200);

        // Same recipient cannot claim twice from the same drop
        assert_eq!(
            client.try_claim_drop(&drop_id, &r1, &sig1),
            Err(Ok(ClaimError::AlreadyClaimedDrop))
        );

        // Claim second slot cleanly
        let sig2 = sign_claim_for_recipient(&env, &escrow_id, &drop_id, &r2, &sk);
        client.claim_drop(&drop_id, &r2, &sig2);
        assert_eq!(token.balance(&r2), 100);
        assert_eq!(client.get_escrowed_balance(&token_id), 100);

        // Expire and refund remaining 1 unclaimed slot (100 tokens) back to sender
        env.ledger().with_mut(|li| {
            li.timestamp = 2_001;
        });
        let sig3 = sign_claim_for_recipient(&env, &escrow_id, &drop_id, &r3, &sk);
        assert_eq!(
            client.try_claim_drop(&drop_id, &r3, &sig3),
            Err(Ok(ClaimError::Expired))
        );

        client.refund_expired_drop(&drop_id);
        assert_eq!(token.balance(&sender), 800);
        assert_eq!(token.balance(&escrow_id), 0);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);

        let stored = client.get_drop(&drop_id).expect("drop must exist");
        assert_eq!(stored.claimed_count, 2);
        assert_eq!(stored.status, ClaimStatus::Refunded);
    }

    #[test]
    fn test_v311_audit_hardening_invariants() {
        use soroban_sdk::testutils::storage::Persistent as _;
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.max_entry_ttl = 3_110_400;
        });

        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let r1 = Address::generate(&env);

        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        StellarAssetClient::new(&env, &token_id).mint(&sender, &500);

        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian.clone()),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        // 1. propose_guardian rejects nominating the active guardian itself
        assert_eq!(
            client.try_propose_guardian(&guardian),
            Err(Ok(ClaimError::InvalidAddress))
        );

        // 2. propose_upgrade blocks silent overwrite until cancel_upgrade is called
        let wasm_a = BytesN::from_array(&env, &[0xAAu8; 32]);
        let wasm_b = BytesN::from_array(&env, &[0xBBu8; 32]);
        client.propose_upgrade(&wasm_a);
        assert_eq!(
            client.try_propose_upgrade(&wasm_b),
            Err(Ok(ClaimError::AlreadyExists))
        );
        client.cancel_upgrade();
        client.propose_upgrade(&wasm_b);
        assert_eq!(client.get_pending_upgrade().unwrap().new_wasm_hash, wasm_b);
        client.cancel_upgrade();

        // 3. Active DropReceipt gets max TTL (survives extend_drop_expiry)
        let sk = SigningKey::from_bytes(&[42u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let drop_id = BytesN::from_array(&env, &[0x55u8; 32]);
        client.create_drop(&drop_id, &sender, &token_id, &100, &2, &pk, &2_000, &true);
        let sig1 = sign_claim_for_recipient(&env, &escrow_id, &drop_id, &r1, &sk);
        client.claim_drop(&drop_id, &r1, &sig1);

        let receipt_ttl = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::DropReceipt(drop_id.clone(), r1.clone()))
        });
        assert_eq!(receipt_ttl, CLAIM_TTL_MAX_LEDGERS);

        // 4. Cancelling remaining slot zeroes EscrowedBalance and removes the persistent key
        client.cancel_drop(&drop_id);
        assert_eq!(client.get_escrowed_balance(&token_id), 0);
        let key_still_present = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .has(&DataKey::EscrowedBalance(token_id.clone()))
        });
        assert!(!key_still_present);
    }

    #[contract]
    pub struct OutboundSurchargeToken;

    #[contractimpl]
    impl OutboundSurchargeToken {
        pub fn init(env: Env, sender: Address, amount: i128) {
            env.storage().instance().set(&sender, &amount);
        }

        pub fn set_surcharge_active(env: Env, active: bool) {
            env.storage()
                .instance()
                .set(&symbol_short!("surchg"), &active);
        }

        pub fn balance(env: Env, id: Address) -> i128 {
            env.storage().instance().get(&id).unwrap_or(0)
        }

        pub fn transfer(env: Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let surchg: bool = env
                .storage()
                .instance()
                .get(&symbol_short!("surchg"))
                .unwrap_or(false);
            let extra = if surchg { amount } else { 0 };
            let from_bal: i128 = env.storage().instance().get(&from).unwrap_or(0);
            let to_bal: i128 = env.storage().instance().get(&to).unwrap_or(0);
            let total_debit = amount + extra;
            assert!(from_bal >= total_debit);
            env.storage()
                .instance()
                .set(&from, &(from_bal - total_debit));
            env.storage().instance().set(&to, &(to_bal + amount));
        }
    }

    #[test]
    fn test_v312_upgrade_delay_monotonic_and_blocked_while_pending() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 10_000;
            li.max_entry_ttl = 3_110_400;
        });
        let guardian = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        client.set_upgrade_delay(&MAX_UPGRADE_DELAY_SECS);
        assert_eq!(client.get_upgrade_delay(), MAX_UPGRADE_DELAY_SECS);

        // Downgrading delay back to 48h must fail
        assert_eq!(
            client.try_set_upgrade_delay(&MIN_UPGRADE_DELAY_SECS),
            Err(Ok(ClaimError::InvalidUpgradeDelay))
        );

        // Changing delay while a PendingUpgrade exists must fail
        let wasm_a = BytesN::from_array(&env, &[0x11u8; 32]);
        client.propose_upgrade(&wasm_a);
        assert_eq!(
            client.try_set_upgrade_delay(&MAX_UPGRADE_DELAY_SECS),
            Err(Ok(ClaimError::AlreadyExists))
        );
    }

    #[test]
    fn test_v312_pending_upgrade_expires_and_clears_on_guardian_rotation() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.max_entry_ttl = 3_110_400;
        });
        let guardian = Address::generate(&env);
        let new_guardian = Address::generate(&env);
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let wasm_a = BytesN::from_array(&env, &[0x22u8; 32]);
        let pending = client.propose_upgrade(&wasm_a);
        assert_eq!(
            pending.expires_at,
            pending.execute_after + UPGRADE_EXECUTION_WINDOW_SECS
        );

        // Warp past expires_at -> must reject as expired
        env.ledger().with_mut(|li| {
            li.timestamp = pending.expires_at + 1;
        });
        assert_eq!(
            client.try_execute_upgrade(),
            Err(Ok(ClaimError::UpgradeProposalExpired))
        );

        // Cancel, re-propose, rotate guardian -> pending upgrade must be cleared
        client.cancel_upgrade();
        client.propose_upgrade(&wasm_a);
        assert!(client.get_pending_upgrade().is_some());
        client.propose_guardian(&new_guardian);
        client.accept_guardian();
        assert_eq!(client.get_guardian(), Some(new_guardian));
        assert!(client.get_pending_upgrade().is_none());
    }

    #[test]
    fn test_v312_extend_ttl_always_extends_claim_and_drop_no_silent_noop() {
        use soroban_sdk::testutils::storage::Persistent as _;
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.sequence_number = 100;
            li.max_entry_ttl = 3_110_400;
        });

        let admin = Address::generate(&env);
        let sender = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin).address();
        StellarAssetClient::new(&env, &token_id).mint(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (None::<Address>,));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[0xA1u8; 32]);
        let drop_id = BytesN::from_array(&env, &[0xB2u8; 32]);

        // 14-day claim and drop (initial TTL = 806_400 ledgers)
        let exp_14d = 1_000 + 14 * 86_400;
        client.create_claim(&claim_id, &sender, &token_id, &100, &pk, &exp_14d, &true);
        client.create_drop(&drop_id, &sender, &token_id, &100, &2, &pk, &exp_14d, &true);

        let exp_30d = 1_000 + 30 * 86_400;
        let expected_30d_ttl = compute_claim_ttl_ledgers(1_000, exp_30d);
        assert!(expected_30d_ttl >= 1_267_200);

        // Immediately extend to 30d: previously skipped because ttl/2 < current_ttl < ttl
        client.extend_claim_expiry(&claim_id, &exp_30d);
        client.extend_drop_expiry(&drop_id, &exp_30d);

        let claim_ttl = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Claim(claim_id.clone()))
        });
        let drop_ttl = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Drop(drop_id.clone()))
        });
        assert!(claim_ttl >= 1_267_200, "claim ttl {claim_ttl} not extended");
        assert!(drop_ttl >= 1_267_200, "drop ttl {drop_ttl} not extended");

        // Advance ledgers so ttl/2 < current_ttl < ttl, then verify extend_*_ttl actually bumps
        env.ledger().with_mut(|li| {
            li.sequence_number += 100_000;
        });
        client.extend_claim_ttl(&claim_id);
        client.extend_drop_ttl(&drop_id);
        let claim_ttl_after = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Claim(claim_id.clone()))
        });
        let drop_ttl_after = env.as_contract(&escrow_id, || {
            env.storage()
                .persistent()
                .get_ttl(&DataKey::Drop(drop_id.clone()))
        });
        assert_eq!(claim_ttl_after, expected_30d_ttl);
        assert_eq!(drop_ttl_after, expected_30d_ttl);
    }

    #[test]
    fn test_v312_rescue_excess_reverts_on_asymmetric_outbound_surcharge_token() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.max_entry_ttl = 3_110_400;
        });

        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token_id = env.register(OutboundSurchargeToken, ());
        let token = OutboundSurchargeTokenClient::new(&env, &token_id);
        token.init(&sender, &200);

        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[9u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[0xC3u8; 32]);
        client.create_claim(&claim_id, &sender, &token_id, &100, &pk, &2_000, &true);
        // Send 60 accidental excess tokens so escrow holds 160 (escrowed=100, excess=60)
        token.transfer(&sender, &escrow_id, &60);
        // Enable 100% outbound surcharge on transfers (debit = 2 * amount)
        token.set_surcharge_active(&true);

        // Rescuing 60 debits 120, leaving 40 < 100 escrowed -> must fail closed & revert!
        assert_eq!(
            client.try_rescue_excess(&token_id, &recipient, &60),
            Err(Ok(ClaimError::UnsupportedTokenBehavior))
        );
        assert_eq!(token.balance(&escrow_id), 160);
        assert_eq!(client.get_escrowed_balance(&token_id), 100);
    }

    #[test]
    fn test_v312_unmocked_auth_enforced_across_all_mutating_entrypoints() {
        let env = Env::default();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.max_entry_ttl = 3_110_400;
        });

        let admin = Address::generate(&env);
        let guardian = Address::generate(&env);
        let new_guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let dest = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(admin).address();

        // Uninitialized contract state (simulate legacy deploy without __constructor): init without auth must fail
        let uninit_id = env.register(ClaimEscrowContract, (None::<Address>,));
        env.as_contract(&uninit_id, || {
            env.storage().instance().remove(&DataKey::Initialized);
        });
        let uninit = ClaimEscrowContractClient::new(&env, &uninit_id);
        assert!(uninit.try_init(&guardian).is_err());

        // Seed initialized contract with a guardian, pending guardian, pending upgrade, claim, and drop
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian.clone()),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);
        let wasm_a = BytesN::from_array(&env, &[0x44u8; 32]);
        let sk = SigningKey::from_bytes(&[12u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let claim_id = BytesN::from_array(&env, &[0xD4u8; 32]);
        let drop_id = BytesN::from_array(&env, &[0xE5u8; 32]);

        env.mock_all_auths();
        StellarAssetClient::new(&env, &token_id).mint(&sender, &1_000);
        client.create_claim(&claim_id, &sender, &token_id, &100, &pk, &2_000, &true);
        client.create_drop(&drop_id, &sender, &token_id, &100, &2, &pk, &2_000, &true);
        client.propose_guardian(&new_guardian);
        client.propose_upgrade(&wasm_a);

        // Clear all mocked auths -> every privileged/sender mutation must reject!
        env.set_auths(&[]);
        assert!(client.try_propose_guardian(&dest).is_err());
        assert!(client.try_cancel_guardian().is_err());
        assert!(client.try_accept_guardian().is_err());
        assert!(client
            .try_set_upgrade_delay(&MAX_UPGRADE_DELAY_SECS)
            .is_err());
        assert!(client.try_propose_upgrade(&wasm_a).is_err());
        assert!(client.try_cancel_upgrade().is_err());
        assert!(client.try_lock_upgrades().is_err());
        assert!(client.try_set_deposits_paused(&true).is_err());
        assert!(client.try_rescue_excess(&token_id, &dest, &1).is_err());

        let batch = Vec::from_array(
            &env,
            [BatchClaimItem {
                claim_id: BytesN::from_array(&env, &[0xF6u8; 32]),
                amount: 10,
                claim_pubkey: pk.clone(),
                expires_at: 2_000,
                cancellable: true,
            }],
        );
        assert!(client
            .try_create_claim_batch(&sender, &token_id, &batch)
            .is_err());
        assert!(client.try_extend_claim_expiry(&claim_id, &2_500).is_err());
        assert!(client
            .try_create_drop(
                &BytesN::from_array(&env, &[0xF7u8; 32]),
                &sender,
                &token_id,
                &10,
                &2,
                &pk,
                &2_000,
                &true,
            )
            .is_err());
        assert!(client.try_cancel_drop(&drop_id).is_err());
        assert!(client.try_cancel_drop_to(&drop_id, &dest).is_err());
        assert!(client.try_extend_drop_expiry(&drop_id, &2_500).is_err());

        env.ledger().with_mut(|li| {
            li.timestamp = 1_000 + MIN_UPGRADE_DELAY_SECS + 1;
        });
        assert!(client.try_execute_upgrade().is_err());
        assert!(client.try_refund_expired_to(&claim_id, &dest).is_err());
        assert!(client.try_refund_expired_drop_to(&drop_id, &dest).is_err());
    }

    #[test]
    fn test_v320_outbound_surcharge_blocked_on_claim_and_claim_drop() {
        let env = Env::default();
        env.mock_all_auths();
        env.ledger().with_mut(|li| {
            li.timestamp = 1_000;
            li.max_entry_ttl = 3_110_400;
        });
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let recipient = Address::generate(&env);
        let token_id = env.register(OutboundSurchargeToken, ());
        let tok = OutboundSurchargeTokenClient::new(&env, &token_id);
        tok.init(&sender, &1_000);

        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[0x42u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());

        // Deposit two claims (100 each => escrowed = 200) while surcharge is OFF.
        let id1 = BytesN::from_array(&env, &[0xA1u8; 32]);
        let id2 = BytesN::from_array(&env, &[0xA2u8; 32]);
        client.create_claim(&id1, &sender, &token_id, &100, &pk, &50_000, &true);
        client.create_claim(&id2, &sender, &token_id, &100, &pk, &50_000, &true);

        // Turn ON outbound surcharge (debits 2x from contract on transfer!).
        tok.set_surcharge_active(&true);
        let msg = env.as_contract(&escrow_id, || {
            build_claim_sign_payload(&env, &id1, &recipient)
        });
        let mut msg_vec = [0u8; 256];
        let mlen = msg.len() as usize;
        msg.copy_into_slice(&mut msg_vec[..mlen]);
        let sig = BytesN::from_array(&env, &sk.sign(&msg_vec[..mlen]).to_bytes());

        // Claim MUST revert with UnsupportedTokenBehavior to preserve other depositors' solvency!
        let err = client
            .try_claim(&id1, &recipient, &sig)
            .unwrap_err()
            .unwrap();
        assert_eq!(err, ClaimError::UnsupportedTokenBehavior);

        // Same check on claim_drop
        tok.set_surcharge_active(&false);
        let drop_id = BytesN::from_array(&env, &[0xA3u8; 32]);
        client.create_drop(&drop_id, &sender, &token_id, &50, &2, &pk, &50_000, &true);
        tok.set_surcharge_active(&true);
        let dmsg = env.as_contract(&escrow_id, || {
            build_claim_sign_payload(&env, &drop_id, &recipient)
        });
        let dlen = dmsg.len() as usize;
        dmsg.copy_into_slice(&mut msg_vec[..dlen]);
        let dsig = BytesN::from_array(&env, &sk.sign(&msg_vec[..dlen]).to_bytes());
        let derr = client
            .try_claim_drop(&drop_id, &recipient, &dsig)
            .unwrap_err()
            .unwrap();
        assert_eq!(derr, ClaimError::UnsupportedTokenBehavior);
    }

    #[test]
    fn test_v320_extend_drop_expiry_capped_at_45d_protects_receipt_ttl() {
        let env = Env::default();
        env.mock_all_auths();
        let t0 = 1_000_000u64;
        env.ledger().with_mut(|li| {
            li.timestamp = t0;
            li.max_entry_ttl = 3_110_400;
        });
        let guardian = Address::generate(&env);
        let sender = Address::generate(&env);
        let token_id = env
            .register_stellar_asset_contract_v2(guardian.clone())
            .address();
        token::StellarAssetClient::new(&env, &token_id).mint(&sender, &1_000);
        let escrow_id = env.register(ClaimEscrowContract, (Some(guardian),));
        let client = ClaimEscrowContractClient::new(&env, &escrow_id);

        let sk = SigningKey::from_bytes(&[0x55u8; 32]);
        let pk = BytesN::from_array(&env, &sk.verifying_key().to_bytes());
        let drop_id = BytesN::from_array(&env, &[0xB1u8; 32]);
        client.create_drop(
            &drop_id,
            &sender,
            &token_id,
            &10,
            &2,
            &pk,
            &(t0 + 25 * 86_400),
            &true,
        );

        // Extending up to exactly t0 + 45d succeeds
        env.ledger().with_mut(|li| {
            li.timestamp = t0 + 20 * 86_400;
        });
        client.extend_drop_expiry(&drop_id, &(t0 + 45 * 86_400));

        // Extending even 1 second past t0 + 45d MUST fail with DurationTooLong!
        env.ledger().with_mut(|li| {
            li.timestamp = t0 + 25 * 86_400;
        });
        let err = client
            .try_extend_drop_expiry(&drop_id, &(t0 + 45 * 86_400 + 1))
            .unwrap_err()
            .unwrap();
        assert_eq!(err, ClaimError::DurationTooLong);
    }
}
