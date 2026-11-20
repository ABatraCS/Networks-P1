// Peering: the payment rule shared by every peering file in this folder.
// Nobody pays anybody.
use switch_program_sdk::wire::{SettleInput2W, SettleOutputW};

fn settle(input: &SettleInput2W) -> SettleOutputW {
    input.out()
}
