//! Test-only neighbours: AS 3 exports only its own routes, while AS 4
//! advertises normally but drops all received packets. Neither speaks our
//! hello protocol. This is not a submission program.
#[path = "../../../../../examples/a4_starter/src/router.rs"]
mod router;
use switch_program_sdk::*;

struct Peer;
impl SwitchProgram for Peer {
    fn init(_: u32, _: Vec<u16>) -> (Self, ProgramSetup) {
        panic!("A4 fixture requires init_with")
    }
    fn init_with(input: InitInput) -> (Self, ProgramSetup) {
        let info = input.a4.expect("A4 fixture");
        let routes = router::table(&info, input.switch_id, &Default::default(), |r, hops| {
            (r.rel != wire::A4_BACKUP).then_some(hops as u64 + r.med as u64)
        });
        let mut setup = router::setup(&routes, false);
        if info.as_id == 4 {
            setup.set_program(text::parse_tiny_program("stage alu=0 mem=0\n drop\n").unwrap());
        }
        (Self, setup)
    }
}

fn rank(input: &wire::RankInputW) -> usize {
    wire::usual_rank(input)
}
fn announce(input: &wire::AnnounceInputW) -> bool {
    if input.as_id == 3 {
        input.route.rel == wire::A4_OWN
    } else {
        wire::usual_announce(input)
    }
}

switch_program!(Peer);
switch_program_sdk::policy_program!(rank, announce);
