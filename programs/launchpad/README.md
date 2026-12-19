# launchpad

The launch factory: one contract users call to launch. `launch` deploys a token (`programs/token`) and its curve
(`programs/curve`) by `CREATE2`, and may make the creator's first buy. Everything it uses is fixed at `init`; there is
no owner and no function that changes anything but the list of launches.

| Selector | Function | Effect |
|---|---|---|
| `0x689df407` | `launch(string name, string symbol, bytes32 salt, uint256 minTokens)`, payable | deploys the token and the curve, returns `(address token, address curve)`; with BNB attached, buys for the creator |
| `0x27cca59f` | `launchCount()` | how many launches there have been |
| `0x7f5780c4` | `launchAt(uint256 i)` | `(address token, address curve, address creator)` of launch `i`, from 0; `NoSuchLaunch()` past the end |
| `0x64fb6f5e` | `predict(address creator, bytes32 salt)` | `(address token, address curve)` that launch would have, whether or not it has happened |
| `0xd5025625` | `terms()` | `(uint256 virtualWei, uint256 virtualTokens, uint256 saleTokens, uint256 thresholdWei)`, the curve terms fixed at `init` |
| `0x9af89836` | `constructorArguments()` | answered only to the token and curve a launch is deploying; `NotLaunching()` to anyone else |

Event `Launched(address indexed token, address indexed curve, address indexed creator, string name, string symbol)`,
topic `0xc5a807b0…95def9`. A name over 32 bytes reverts `NameTooLong()`, a symbol over 12 `SymbolTooLong()`, BNB on
any call but `launch` `ValueNotAccepted()`, and the same creator and salt twice `DeployFailed()`.

`init(feeTo, wbnb, factory, pairCodeHash, virtualWei, virtualTokens, saleTokens, thresholdWei, tokenCode, curveCode)`:
PancakeSwap V2's factory and pair code hash, WBNB, the fee address and the curve's terms, then the token's and the
curve's init code as `bytes`.

## How the init code reaches the factory

Both init codes are given to `init` and kept in the factory's storage a word at a time, with their Keccak hashes beside
them. Inside the factory's own code they would pass EIP-170's limit of 24,576 bytes. Each launch reads them back and
deploys them unchanged: the init code carries no arguments. Instead, each new contract finds its init input empty and
asks its deployer's `constructorArguments()`, which the factory answers from the launch under way, held in transient
storage until both are deployed. A token's arguments name its curve and a curve's name its token, so with arguments in
the init code neither address could be known first; without them, both follow from the held code alone.

`init` writes about 22,100 gas per 32 bytes of code, so the two codes together must stay near 20 KB to fit one
transaction under EIP-7825's cap of 2^24 gas, and each launch reads them back at about 2,100 gas a word.

## Addresses

Both contracts share one salt, `keccak256(creator's 32-byte word ++ salt)`, so nobody can take another creator's
addresses. The token is at the `CREATE2` address of the factory, that salt and the token code's hash, and the curve
likewise with the curve code's hash; `predict` and the kit compute the same.

## A launch, in order

1. The launch is recorded, and its addresses, name and symbol are put in transient storage.
2. The token is deployed: it asks for `(curve, factory, wbnb, pairCodeHash, name, symbol)` and mints the whole supply
   to the curve.
3. The curve is deployed: it asks for `(token, feeTo, factory, wbnb, pairCodeHash, virtualWei, virtualTokens,
   saleTokens, thresholdWei)`, the same for every launch but the token.
4. Transient storage is cleared and `Launched` is logged.
5. With BNB attached, the factory calls the curve's `buy(minTokens)` with all of it and passes every token bought on to
   the creator. The curve's `Bought` event names the factory as the buyer; `Launched` names the creator.

The factory holds its re-entry lock during every outgoing call and creation; `constructorArguments()` is answered
before the lock is checked, since the new contracts ask it from inside the creation. Terms that the curve's `init`
refuses make every launch revert; the factory itself does not check them.

## Promises

Evidence level E0: nothing here has run or been checked. `specs/Model.antt` holds the factory as a state machine whose
only state is its list of launches; Keccak is the parameter `Chain`.

| Promise | Plain sentence |
|---|---|
| `NoOwner` | No address has a privilege: a launch is accepted or refused alike whoever sends it, and no call changes the terms fixed at `init`. |
| `SameTerms` | Every curve a launch deploys is answered the terms fixed at `init`, with only its own token's address in place, and every token the PancakeSwap V2 and WBNB fixed there. |
| `HeldCode` | Every launch's token and curve are deployed from exactly the init code given to `init`, at the addresses that code and the creator's salt give. |
| `CreatesOnly` (trace) | Every contract the factory creates is created from one of the codes it holds. |

Witnesses, `specs/Witness.antt`: a launch from the start and one by a stranger after it, both accepted; a name of 33
bytes refused; the curve answered the terms; a run whose one creation uses held code, and a broken twin whose creation
does not.

## Open goals

None is proved; none is assumed.

- `proofs/Goals.antt`: `no-owner`, `same-terms`, `held-code`.
- The refinement: each entry performs `step` on the launches in storage, and the codes `Held::load` returns are those
  `init` kept. It needs `library/bsc`'s storage model. Until then `CreatesOnly` is stated, not tied to the runs of
  `main`.
- Every function that reaches the library's storage, event or call functions is `#[unconfined]`, as they are, with a
  `limited_to` naming the system calls it may make. The goals of each limit are open, and an unconfined `main` adds
  nothing to Rattle's theorem about a program: the promises rest on the specs above.
- Mutants (a twin that lets one address change the terms, one that deploys other code) are not yet written.

## Tests

`tests/cases.json`: a launch with no buy and what it leaves behind, `predict` before the launch, a first buy, a name
and a symbol too long, a salt reused by one creator and by another, BNB on a view, a launch past the end,
`constructorArguments()` outside a launch, an unknown selector.
