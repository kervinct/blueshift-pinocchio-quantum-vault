use core::mem::MaybeUninit;

use pinocchio::{AccountView, ProgramResult, error::ProgramError};
use solana_winternitz::signature::WinternitzSignature;

pub struct SplitVaultAccounts<'a> {
    pub vault: &'a AccountView,
    pub split: &'a AccountView,
    pub refund: &'a AccountView,
}
impl<'a> TryFrom<&'a [AccountView]> for SplitVaultAccounts<'a> {
    type Error = ProgramError;
    fn try_from(accounts: &'a [AccountView]) -> Result<Self, Self::Error> {
        let [vault, split, refund] = accounts else {
            return Err(ProgramError::NotEnoughAccountKeys);
        };
        Ok(Self {
            vault,
            split,
            refund,
        })
    }
}

pub struct SplitVaultInstructionData {
    pub signature: WinternitzSignature,
    pub amount: [u8; 8],
    pub bump: [u8; 1],
}
impl<'a> TryFrom<&'a [u8]> for SplitVaultInstructionData {
    type Error = ProgramError;
    fn try_from(data: &'a [u8]) -> Result<Self, Self::Error> {
        if data.len() != core::mem::size_of::<SplitVaultInstructionData>() {
            return Err(ProgramError::InvalidInstructionData);
        }
        let mut signature_array = MaybeUninit::<[u8; 896]>::uninit();
        unsafe {
            core::ptr::copy_nonoverlapping(
                data[0..896].as_ptr(),
                signature_array.as_mut_ptr() as *mut u8,
                896,
            );
        }
        Ok(Self {
            signature: WinternitzSignature::from(unsafe { signature_array.assume_init() }),
            bump: data[896..897]
                .try_into()
                .map_err(|_| ProgramError::InvalidInstructionData)?,
            amount: data[897..905]
                .try_into()
                .map_err(|_| ProgramError::InvalidInstructionData)?,
        })
    }
}
pub struct SplitVault<'a> {
    pub accounts: SplitVaultAccounts<'a>,
    pub instruction_data: SplitVaultInstructionData,
}
impl<'a> TryFrom<(&'a [u8], &'a [AccountView])> for SplitVault<'a> {
    type Error = ProgramError;
    fn try_from((data, accounts): (&'a [u8], &'a [AccountView])) -> Result<Self, Self::Error> {
        Ok(Self {
            accounts: SplitVaultAccounts::try_from(accounts)?,
            instruction_data: SplitVaultInstructionData::try_from(data)?,
        })
    }
}
impl<'a> SplitVault<'a> {
    pub const DISCRIMINATOR: &'a u8 = &1;
    pub fn process(&mut self) -> ProgramResult {
        let mut message = [0u8; 72];
        message[0..8].clone_from_slice(self.instruction_data.amount.as_ref());
        message[8..40].clone_from_slice(self.accounts.split.address().as_ref());
        message[40..].clone_from_slice(self.accounts.refund.address().as_ref());
        let hash = self
            .instruction_data
            .signature
            .recover_pubkey(&message)
            .merklize();
        if solana_nostd_sha256::hashv(&[
            hash.as_ref(),
            self.instruction_data.bump.as_ref(),
            crate::ID.as_ref(),
            b"ProgramDerivedAddress",
        ])
        .ne(self.accounts.vault.address().as_ref())
        {
            return Err(ProgramError::MissingRequiredSignature);
        }
        self.accounts.split.set_lamports(
            self.accounts
                .split
                .lamports()
                .checked_add(u64::from_le_bytes(self.instruction_data.amount))
                .ok_or(ProgramError::ArithmeticOverflow)?,
        );
        self.accounts.refund.set_lamports(
            self.accounts.refund.lamports()
                + self
                    .accounts
                    .vault
                    .lamports()
                    .saturating_sub(u64::from_le_bytes(self.instruction_data.amount)),
        );
        self.accounts.vault.close()
    }
}
