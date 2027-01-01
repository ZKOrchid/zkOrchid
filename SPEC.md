# zkOrchid 0.4 language specification

Source text is UTF-8. The command interface trims surrounding whitespace, rejects forbidden control characters and bidirectional embedding or isolate marks, and limits source to 8192 bytes. Identifiers start with an ASCII letter followed by ASCII letters, digits or underscores. Text after // is a comment through the end of a line in computation programs. A library import occupies a single line. Decimal integers have no separators. Names are case-sensitive.

## Computation grammar

Braces in quotes are literal. Unquoted braces mean repetition, square brackets mean optional items and | separates alternatives.

```
program    = { import }, { definition }, { input }, { statement }, "reveal", expr, ";" ;
import     = "import", name, ";" ;
definition = "const", name, ":", scalar, "=", expr, ";"
           | "fn", name, "(", [ param, { ",", param } ], ")", "{",
             { statement }, "return", expr, ";", "}"
           | "struct", name, "{", param, { ",", param }, "}"
           | "enum", name, "{", name, { ",", name }, "}" ;
param      = name, ":", scalar ;
scalar     = "u8" | "u16" | "u32" | "u52" | "bool" | "ZEC" | enum_name ;
input      = ( "private" | "public" ), name, ":",
             ( scalar | struct_name | "[", scalar, ";", bound, "]" ), ";" ;
statement  = "let", [ "mut" ], name, "=", expr, ";"
           | mutable_name, "=", expr, ";"
           | "assert", "(", expr, ")", ";"
           | ( "assert_eq" | "assert_neq" ), "(", expr, ",", expr, ")", ";"
           | "for", name, "in", bound, "..", bound, "{", { statement }, "}" ;
bound      = integer | constant_name ;
expr       = primary, { binary, primary } ;
primary    = integer | "true" | "false" | name | "!", primary | "(", expr, ")"
           | name, "(", [ expr, { ",", expr } ], ")"
           | name, ".", name | name, "::", name
           | name, "[", ( bound | loop_index ), "]" ;
binary     = "*" | "/" | "%" | "+" | "-" | "==" | "!=" | "<" | "<=" | ">" | ">=" | "&&" | "||" ;
```

1. Declarations precede their use. A typed constant is evaluated once from an input-free expression at compile time. Its value must fit the declared type. Constants can be used in functions, array lengths, indices and loop bounds. Functions are inlined, accept scalar arguments and return one scalar. No forward calls or recursion. Unsigned ranges are checked conservatively. Structs are flat and enums are numeric tags starting at zero. At most 16 fields or variants per type, 32 array elements and 32 flattened scalar inputs per program. Array indices are zero-based. Arrays and structs are input forms. Their leaves use literal JSON keys such as "items[2]" and "rule.minimum".
2. Inputs use JSON integers. A bool accepts 0 or 1. uN accepts 0 through 2^N−1. ZEC accepts integer zatoshis from zero to 2,100,000,000,000,000 inclusive. The compiler checks bounds, not dimensional equivalence. An enum value is an integer below its variant count. The circuit also enforces non-power-of-two bounds. The result is a public unsigned integer. Treat zero as a valid result, even if an application requires one.
3. Precedence is ! then *, / and % then + and - then comparisons then && then ||. Binary operators at the same precedence associate left to right. Conditions accept expressions with maximum value at most one. Logical arguments and both select branches are evaluated eagerly. Arithmetic may not exceed 2^53−1. Negative subtraction aborts. Unsigned division rounds down. Remainder is nonnegative and less than the divisor. A zero divisor prevents proving. A statically zero upper bound fails compilation. Floating point and implicit wrapping are unavailable. The statements `assert_eq(a,b)` and `assert_neq(a,b)` require equality and inequality respectively.
4. Built-ins are min(a,b), max(a,b), select(condition,yes,no), zec(whole) and zats(amount). zec scales whole ZEC by 100,000,000. Conversion helpers reject a maximum above the protocol supply. Arithmetic results are ordinary integers. Standard modules payments and ranges provide functions listed on /packages. Module files contain only definitions. Imports are nonrecursive. The CLI resolves built-ins, then adjacent source, then pinned project modules. Packages run no installation hooks.
5. Loops use inclusive start and exclusive end, with 0 ≤ start < end ≤ 32. At most four nested loops and 256 expanded iterations. Bindings introduced inside a loop expire after each iteration. Assignments to enclosing mutable bindings survive. The compiler limits expression nesting to 32, expanded instructions to 512 and the estimated circuit to 2000 rows before common subexpression elimination.
6. Inputs, constants, addition, multiplication, nonnegative subtraction, greater-or-equal and assertion instructions lower to Halo 2. For division the circuit range checks the quotient and remainder, enforces dividend = quotient × divisor + remainder and requires remainder < divisor. The checker reports estimated rows and a power-of-two proving domain, not duration or memory. The optional exhaustive evaluator checks all valid input combinations when total representation width is at most 16 bits. It checks assertions and arithmetic errors, not whether a revealed value is always true.
7. Version 4 proof JSON carries version, source, public, result and proof. The proof is Base64. Public inputs are bound in declaration order, followed by the result. The transcript binds the trimmed source. The verifier reconstructs the circuit and rejects trailing proof bytes. Version 4 uses the BLAKE2b personalization `ZKOrchid-v4`. Versions 2 and 3 retain their original 10-byte personalization (Base64 `WmVjd29vZC12Mg==`) for verification only. Version 2 uses the pre-optimization circuit. Unversioned legacy proofs only support the original two-input arithmetic syntax. Verifiers must authenticate the expected program and independently compare the public fields and result. `verify-policy` accepts version 4 only and requires an exact match against the verifier's trimmed source, full public object and integer result. The file must have exactly the five proof fields. Ordinary `verify` checks the mathematical proof only.
8. Standalone Wasm exports run with i64 arguments in flattened declaration order. Invalid ranges and failed conditions trap. The downloadable evaluator contains no proving system. The separate full Wasm SDK provides proving and verification. Compiled .zkoc files contain source plus readable instructions and are checked by recompilation before execution.

## Test files

Cases form a nonempty JSON array. Each object has exactly `inputs` with every declared field and one expectation. Use `result` for a nonnegative integer, or `should_fail` with `assertion`, `division_by_zero` or `underflow`. Compile errors, malformed cases, invalid inputs and a different failure reason always fail the test. Test files disclose private inputs.

## Payment grammar

```
invoice testnet {
    recipient: ShieldedAddress;
    pay recipient 0.25 ZEC;
}
```

The address declaration is optional for compatibility. This grammar is whitespace-delimited, requires semicolons attached as shown and has no comments. Use a positive decimal amount with up to eight fractional digits. The network token is `testnet` for the `invoice` operation or `mainnet` for the separate `invoice-mainnet` operation. A runtime recipient must be a Sapling address or supported shielded-only unified address on that network. A mismatch between operation, source and address is an error. ZIP 321 requests are public to anyone with the URI. Application proofs are independent of wallet authorization.
