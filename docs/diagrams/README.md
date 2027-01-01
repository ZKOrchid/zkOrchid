# zkOrchid diagrams

## [Choose what to reveal](https://zkorchid.com/#language)

![With private inputs 17 and 23, product.zko reveals 391. threshold.zko reveals only that the public minimum of 350 is met.](01-disclosure.svg)

## [Verify a browser proof with the CLI](https://zkorchid.com/tools#prove)

![The WebAssembly prover generated 1,920 proof bytes for threshold.zko. The native CLI checked the JSON against the expected source.](02-proof-flow.svg)

## [Check a changed result](https://zkorchid.com/verification#proofs)

![For a total of 391, a yes at 391 verifies. Editing that answer to no fails. A new proof of no at 392 verifies.](03-tamper-check.svg)

## [Apply a basket minimum](https://zkorchid.com/docs#collections)

![Two baskets totaling 0.010 and 0.012 ZEC each satisfy the same public minimum of 0.010 ZEC. The proof omits the private amounts.](04-basket.svg)

## [Review a testnet invoice](https://zkorchid.com/tools#wallet)

![A 0.25 ZEC testnet invoice produces a ZIP 321 request that a wallet user can review before approving payment.](05-invoice.svg)

## [Test every spending cap input](https://zkorchid.com/docs#tests)

![All 65,536 input pairs returned the smaller of the amount and limit. The cap reduced 32,640 amounts and left 32,896 unchanged.](06-coverage.svg)
