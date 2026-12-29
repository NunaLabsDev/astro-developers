#![no_std]

//! Pure `#![no_std]` solvency, conservation, TTL, and governance-timelock helpers
//! for `ClaimEscrowContract v3.2.0`.
//!
//! Separated from Soroban SDK bindings so every safety-critical invariant can be
//! verified bit-precisely with the Kani Rust Verifier (`cargo kani`).

pub const MIN_SECS_PER_LEDGER: u64 = 3;
pub const DAY_IN_LEDGERS_CONSERVATIVE: u32 = 28_800;
pub const CLAIM_TTL_MIN_LEDGERS: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 14;
pub const CLAIM_TTL_BUFFER_LEDGERS: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 14;
/// 60 days @ 3s/ledger (50 days even @ 2.5s/ledger).
pub const CLAIM_TTL_MAX_LEDGERS: u32 = DAY_IN_LEDGERS_CONSERVATIVE * 60;
pub const MAX_CLAIM_DURATION_SECS: u64 = 30 * 86_400;
/// Hard cumulative lifetime cap for drops so early `DropReceipt` entries (TTL = CLAIM_TTL_MAX_LEDGERS)
/// can NEVER archive while the drop remains open, even at 2.5s/ledger.
pub const MAX_DROP_TOTAL_LIFETIME_SECS: u64 = 45 * 86_400;
pub const MIN_UPGRADE_DELAY_SECS: u64 = 48 * 3_600;
pub const DEFAULT_UPGRADE_DELAY_SECS: u64 = 48 * 3_600;
pub const MAX_UPGRADE_DELAY_SECS: u64 = 30 * 86_400;
pub const UPGRADE_EXECUTION_WINDOW_SECS: u64 = 7 * 86_400;
pub const MAX_DROP_CLAIMS: u32 = 1_000;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum MathError {
    InvalidAmount,
    InvalidExpiry,
    DurationTooLong,
    InsufficientExcess,
    Overflow,
    DropExhausted,
    UpgradesLocked,
    AlreadyExists,
    InvalidUpgradeDelay,
    UpgradeTimelockActive,
    UpgradeProposalExpired,
}

/// Computes conservative ledger TTL for a claim/drop given `now` and `expires_at`.
pub fn compute_claim_ttl_ledgers(now: u64, expires_at: u64) -> u32 {
    let duration_secs = expires_at.saturating_sub(now);
    let duration_ledgers = (duration_secs / MIN_SECS_PER_LEDGER).min(u32::MAX as u64) as u32;
    duration_ledgers
        .saturating_add(CLAIM_TTL_BUFFER_LEDGERS)
        .clamp(CLAIM_TTL_MIN_LEDGERS, CLAIM_TTL_MAX_LEDGERS)
}

/// Validates a monotonic expiry extension bounded by both `now + 30d` and an optional
/// cumulative lifetime cap `max_expires_at` (used on drops to protect `DropReceipt` TTL).
pub fn validate_expiry_extension(
    now: u64,
    current_expires_at: u64,
    new_expires_at: u64,
    max_expires_at: Option<u64>,
) -> Result<(), MathError> {
    if new_expires_at <= current_expires_at || new_expires_at <= now {
        return Err(MathError::InvalidExpiry);
    }
    if new_expires_at - now > MAX_CLAIM_DURATION_SECS {
        return Err(MathError::DurationTooLong);
    }
    if let Some(cap) = max_expires_at {
        if new_expires_at > cap {
            return Err(MathError::DurationTooLong);
        }
    }
    Ok(())
}

/// Computes exact refund amount for remaining unclaimed drop slots.
pub fn compute_drop_refund_amount(
    amount_per_claim: i128,
    max_claims: u32,
    claimed_count: u32,
) -> Result<i128, MathError> {
    if amount_per_claim <= 0 {
        return Err(MathError::InvalidAmount);
    }
    let remaining_slots = max_claims
        .checked_sub(claimed_count)
        .ok_or(MathError::Overflow)?;
    if remaining_slots == 0 {
        return Err(MathError::DropExhausted);
    }
    amount_per_claim
        .checked_mul(remaining_slots as i128)
        .ok_or(MathError::Overflow)
}

/// Validates `rescue_excess` so accidental transfer rescue can never touch escrowed funds.
/// Returns the remaining excess balance (`>= 0`) after the rescue.
pub fn validate_rescue_excess(
    total_balance: i128,
    escrowed: i128,
    rescue_amount: i128,
) -> Result<i128, MathError> {
    if rescue_amount <= 0 {
        return Err(MathError::InvalidAmount);
    }
    let excess = total_balance
        .checked_sub(escrowed)
        .ok_or(MathError::InsufficientExcess)?;
    if rescue_amount > excess {
        return Err(MathError::InsufficientExcess);
    }
    Ok(excess - rescue_amount)
}

/// Post-transfer solvency check blocking outbound-surcharge / fee-on-transfer tokens.
pub fn verify_post_transfer_solvency(balance_after: i128, escrowed_after: i128) -> bool {
    balance_after >= escrowed_after
}

/// Validates monotonic governance upgrade timelock delay changes (`48h <= cur <= new <= 30d`).
pub fn validate_upgrade_delay(
    current_delay: u64,
    new_delay: u64,
    locked: bool,
    has_pending: bool,
) -> Result<(), MathError> {
    if locked {
        return Err(MathError::UpgradesLocked);
    }
    if has_pending {
        return Err(MathError::AlreadyExists);
    }
    if !(MIN_UPGRADE_DELAY_SECS..=MAX_UPGRADE_DELAY_SECS).contains(&new_delay)
        || new_delay < current_delay
    {
        return Err(MathError::InvalidUpgradeDelay);
    }
    Ok(())
}

/// Validates upgrade execution against locked state, lower timelock bound, and expiry window.
pub fn validate_upgrade_execution(
    now: u64,
    execute_after: u64,
    expires_at: u64,
    locked: bool,
) -> Result<(), MathError> {
    if locked {
        return Err(MathError::UpgradesLocked);
    }
    if now < execute_after {
        return Err(MathError::UpgradeTimelockActive);
    }
    if now > expires_at {
        return Err(MathError::UpgradeProposalExpired);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_extension_enforces_cumulative_drop_cap() {
        let t0 = 1_000_000u64;
        let max_exp = t0 + MAX_DROP_TOTAL_LIFETIME_SECS;
        assert_eq!(
            validate_expiry_extension(
                t0 + 20 * 86_400,
                t0 + 30 * 86_400,
                t0 + 45 * 86_400,
                Some(max_exp)
            ),
            Ok(())
        );
        assert_eq!(
            validate_expiry_extension(
                t0 + 20 * 86_400,
                t0 + 30 * 86_400,
                t0 + 45 * 86_400 + 1,
                Some(max_exp)
            ),
            Err(MathError::DurationTooLong)
        );
    }

    #[test]
    fn rescue_and_solvency_reject_deficits() {
        assert_eq!(validate_rescue_excess(150, 100, 50), Ok(0));
        assert_eq!(
            validate_rescue_excess(150, 100, 51),
            Err(MathError::InsufficientExcess)
        );
        assert!(!verify_post_transfer_solvency(99, 100));
        assert!(verify_post_transfer_solvency(100, 100));
    }
}

#[cfg(kani)]
mod proofs {
    use super::*;

    #[kani::proof]
    fn proof_claim_ttl_always_clamped() {
        let now: u64 = kani::any();
        let expires_at: u64 = kani::any();
        let ttl = compute_claim_ttl_ledgers(now, expires_at);
        assert!(ttl >= CLAIM_TTL_MIN_LEDGERS);
        assert!(ttl <= CLAIM_TTL_MAX_LEDGERS);
    }

    #[kani::proof]
    fn proof_drop_max_lifetime_strictly_below_receipt_ttl_even_at_2_5s_ledgers() {
        // CLAIM_TTL_MAX_LEDGERS * 2.5s = CLAIM_TTL_MAX_LEDGERS * 25 / 10
        let secs_tenths: u64 = kani::any();
        kani::assume(secs_tenths >= 25 && secs_tenths <= 60);
        let receipt_lifetime_secs_x10 = (CLAIM_TTL_MAX_LEDGERS as u64) * secs_tenths;
        let max_drop_secs_x10 = MAX_DROP_TOTAL_LIFETIME_SECS * 10;
        assert!(max_drop_secs_x10 < receipt_lifetime_secs_x10);
    }

    #[kani::proof]
    fn proof_expiry_extension_monotonic_and_capped() {
        let now: u64 = kani::any();
        let current_exp: u64 = kani::any();
        let new_exp: u64 = kani::any();
        let cap: u64 = kani::any();
        if validate_expiry_extension(now, current_exp, new_exp, Some(cap)).is_ok() {
            assert!(new_exp > current_exp);
            assert!(new_exp > now);
            assert!(new_exp - now <= MAX_CLAIM_DURATION_SECS);
            assert!(new_exp <= cap);
        }
    }

    #[kani::proof]
    fn proof_drop_refund_conservation_all_slots() {
        // Prove exact conservation across all (claimed, max_claims) pairs at 1 XLM (10^7 stroops);
        // constant multiplier keeps CBMC encoding linear. Unbounded `amt ∈ Z+` distributivity is
        // proved in `contracts/claim-escrow/formal/invariants.smt2` (Theorem 2) and SymPy.
        let amt: i128 = 10_000_000i128;
        let max_claims: u32 = kani::any();
        let claimed: u32 = kani::any();
        kani::assume(max_claims >= 1 && max_claims <= MAX_DROP_CLAIMS);
        kani::assume(claimed <= max_claims);
        if let Ok(refund) = compute_drop_refund_amount(amt, max_claims, claimed) {
            assert!(claimed < max_claims);
            assert!(refund > 0);
            let paid = amt * (claimed as i128);
            let total = amt * (max_claims as i128);
            assert_eq!(paid + refund, total);
        }
    }

    #[kani::proof]
    fn proof_drop_refund_boundaries_full_i128() {
        // Verify full i128::MIN..=i128::MAX domain never panics and enforces exact boundary errors.
        let amt: i128 = kani::any();
        let max_claims: u32 = kani::any();
        let claimed: u32 = kani::any();

        if amt <= 0 {
            assert_eq!(
                compute_drop_refund_amount(amt, max_claims, claimed),
                Err(MathError::InvalidAmount)
            );
        } else if claimed > max_claims {
            assert_eq!(
                compute_drop_refund_amount(amt, max_claims, claimed),
                Err(MathError::Overflow)
            );
        } else if claimed == max_claims {
            assert_eq!(
                compute_drop_refund_amount(amt, max_claims, claimed),
                Err(MathError::DropExhausted)
            );
        }

        if amt > 0 {
            assert_eq!(compute_drop_refund_amount(amt, 1, 0), Ok(amt));
            if amt <= i128::MAX / 2 {
                assert_eq!(compute_drop_refund_amount(amt, 2, 0), Ok(amt + amt));
            } else {
                assert_eq!(
                    compute_drop_refund_amount(amt, 2, 0),
                    Err(MathError::Overflow)
                );
            }
            if amt > i128::MAX / (MAX_DROP_CLAIMS as i128) {
                assert_eq!(
                    compute_drop_refund_amount(amt, MAX_DROP_CLAIMS, 0),
                    Err(MathError::Overflow)
                );
            } else {
                let refund = compute_drop_refund_amount(amt, MAX_DROP_CLAIMS, 0).unwrap();
                assert!(refund >= amt);
            }
        }
    }

    #[kani::proof]
    fn proof_rescue_excess_never_dips_into_escrow() {
        let total_balance: i128 = kani::any();
        let escrowed: i128 = kani::any();
        let rescue_amt: i128 = kani::any();
        kani::assume(escrowed >= 0);
        if let Ok(remaining_excess) = validate_rescue_excess(total_balance, escrowed, rescue_amt) {
            assert!(rescue_amt > 0);
            assert!(total_balance >= escrowed);
            assert!(remaining_excess >= 0);
            assert_eq!(total_balance - rescue_amt, escrowed + remaining_excess);
            assert!(total_balance - rescue_amt >= escrowed);
        }
    }

    #[kani::proof]
    fn proof_solvency_post_transfer_exact() {
        let bal_after: i128 = kani::any();
        let esc_after: i128 = kani::any();
        assert_eq!(
            verify_post_transfer_solvency(bal_after, esc_after),
            bal_after >= esc_after
        );
    }

    #[kani::proof]
    fn proof_upgrade_delay_monotonic_and_locked() {
        let cur: u64 = kani::any();
        let next: u64 = kani::any();
        let locked: bool = kani::any();
        let has_pending: bool = kani::any();
        if validate_upgrade_delay(cur, next, locked, has_pending).is_ok() {
            assert!(!locked);
            assert!(!has_pending);
            assert!(next >= MIN_UPGRADE_DELAY_SECS);
            assert!(next <= MAX_UPGRADE_DELAY_SECS);
            assert!(next >= cur);
        }
    }

    #[kani::proof]
    fn proof_upgrade_timelock_bounds() {
        let now: u64 = kani::any();
        let execute_after: u64 = kani::any();
        let expires_at: u64 = kani::any();
        let locked: bool = kani::any();
        if validate_upgrade_execution(now, execute_after, expires_at, locked).is_ok() {
            assert!(!locked);
            assert!(now >= execute_after);
            assert!(now <= expires_at);
        }
    }
}
