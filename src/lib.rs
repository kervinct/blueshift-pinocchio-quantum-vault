use pinocchio::{AccountView, Address, ProgramResult, error::ProgramError, program_entrypoint};
use solana_address::address;

program_entrypoint!(process_instruction);

mod instructions;
use instructions::*;

pub const ID: Address = address!("22222222222222222222222222222222222222222222");

pub fn process_instruction(
    _program_id: &Address,
    accounts: &[AccountView],
    instruction_data: &[u8],
) -> ProgramResult {
    match instruction_data.split_first() {
        Some((OpenVault::DISCRIMINATOR, data)) => OpenVault::try_from((data, accounts))?.process(),
        Some((SplitVault::DISCRIMINATOR, data)) => {
            SplitVault::try_from((data, accounts))?.process()
        }
        Some((CloseVault::DISCRIMINATOR, data)) => {
            CloseVault::try_from((data, accounts))?.process()
        }
        _ => Err(ProgramError::InvalidInstructionData),
    }
}
