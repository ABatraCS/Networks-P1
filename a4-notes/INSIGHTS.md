# Insights

Facts about the game worked out from the docs, the kit source and our data.
Each entry gives where it comes from. Strategy decisions belong in the
harness pads and `harness/common/team.md`, not here.

## Multi-party agreement files (2026-11-16)

### What 3–4 party files are for

- **Joint bid.** A file with no links is a bid for an auction lot.
  - The shared cache is sold only to joint bids.
  - A winning file runs to the end of the season and cannot be declined.
  - Sources: `examples/agreements/joint_bid`, `docs/a4-auction-2-items.md`
    §Joint bids, `Round-3-update-agent-pickup.md` §4.
- **Club.** Every pair of members peers.
  - Each member pays into a pot per Mb it sent to the others, and the pot is
    split equally.
  - Members who send more than the average pay; the others are paid.
  - Source: `examples/agreements/club`.
- **One rule over several borders.** A file's payment rule sees every border
  between its parties. A 2-party file sees only its own border.

### A 3-party transit chain is allowed

- `links` may hold any pairs of the file's parties, for example
  `[("A","B","transit"), ("B","C","transit")]`: A buys from B, B buys from C.
- The deal parser checks only two things: that each link is between two of
  the file's parties, and that the link kind is known
  (`src/a4/deal.rs:132-136`).

### What the rules make a chain do

- **Interconnect.** Each link needs a real IXP interconnect (R3): A–B and B–C
  must each meet at an IXP. A and C need not.
- **Routing under the usual rule (R22).**
  - B announces routes from its provider C to its customer A.
  - B announces its customer A to C.
  - B's own routing policy can differ. The file opens links; it does not set
    anyone's policy.
- **Payment.** The rule can tie payments across both borders, for example A
  paying for the Mb that B passes on to C. Two separate 2-party files cannot.
- **Signing.**
  - All parties must sign before the cutoff.
  - One decline closes the whole file, both links included.
  - Each party has one cap for the whole file.
- **Sham deals (R33).** Payments far from the value of the metered traffic
  are flagged.

### Still open

What a third party adds over two 2-party transit files, in our seating. Test
it in the kit before choosing.
