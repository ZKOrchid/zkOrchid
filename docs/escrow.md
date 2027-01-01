# Shielded escrow with a timeout

Design draft for discussion. No ZIP number, network activation or new transaction type exists for this proposal. Today's zkOrchid proofs are checked by applications.

## Proposed rule

The payer locks a positive amount for a specific beneficiary and designates a release authority, a refund destination and an expiry block height H. The deposit must give both parties enough encrypted information to recover their respective claims. Until H the authority may approve a single release to the beneficiary. At H or later the payer may reclaim the deposit. Either action consumes the entire lock. Fees come from separate inputs so that the recipient receives the exact promised amount.

The decisive height is the height of the candidate block. A wallet clock or a timestamp supplied by an application cannot decide eligibility. A release that was valid when signed may expire before inclusion.

## What a node would need to check

1. Recognize a versioned lock that cannot also be spent using the ordinary note path. Require a supported network and rule version, one unspent lock and a valid commitment to its terms.
2. Enforce the height condition, the authorization for that path, the exact committed destination and amount, and transaction-wide value conservation. Bind the authorization to the network, lock and transaction effects. Reject unknown versions.
3. Consume the lock once across both paths. On a chain reorganization, restore the previous state and reevaluate eligibility at the new block height. Wallets must follow the same rollback rules.

## Acceptance cases for two independent implementations

| Candidate block | Action | Expected decision |
| --- | --- | --- |
| H − 1 | Authority releases the exact deposit to the beneficiary | Accept |
| H − 1 | Payer requests a refund | Reject |
| H | Authority submits a release signed at H − 1 | Reject |
| H | Payer refunds the full amount to the original destination | Accept |
| Either | Wrong signer, destination, network or amount | Reject |
| Either | Spend through the ordinary note path or consume a spent lock | Reject |
| H after rollback of a release at H − 1 | Refund a lock that is unspent on the new chain | Accept |

## Decisions still needed

Specify canonical encoding, proof statement, authorization, encrypted recovery data, fee policy and bounded validation costs before writing consensus code. Evaluate whether the lock type, expiry or spend path could identify participants. Measure validation and storage overhead on a development network. Commission independent review and publish interoperable transaction vectors before proposing activation through the [ZIP process](https://zips.z.cash/zip-0000). The existing [Orchard action rules](https://zips.z.cash/zip-0224) remain unchanged.
