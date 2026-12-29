# Dilithium

Dilithium is an open-source project for reconstructing electric vehicle
charging sessions and proposing fleet reimbursements from metered energy.
The initial target is a synthetic, offline comparison with [Ferenginar](https://github.com/abakuc/ferenginar)
and [Latinum](https://github.com/abakuc/latinum). No device access, bank
payments or production operation are implied.

[MIT licence](LICENSE)

## Run locally

Use Go 1.27.1 or later, Make and rustup. The Rust toolchain file selects
1.85.1 and the wasm32-unknown-unknown target. Build from a clean checkout.

```sh
make verify
./out/dilithium simulate --scenario fleet
./out/dilithium session < cmd/dilithium/fleet.json
./out/dilithium schedule < examples/schedule.json
./out/dilithium start
```

Open [the local inspector](http://127.0.0.1:8798) and select **Two confirmed rates**
to see a boundary reading change the credit from £2.31 to £4.62. Try a
conflicting duplicate to see why the operator must investigate. The local
server also accepts JSON on POST /sessions and POST /schedule. It has no
transfer endpoint. Stop it with Ctrl-C. Keep the executable and its sibling
Wasm file together.

## Reproduce the independent comparison

With trusted sibling checkouts containing the EV-01 commands, run
`make integration`. Set FERENGINAR and LATINUM to override their paths.
Ferenginar supplies a separately calculated plan. Dilithium receives the
close before the open and a duplicate close. The plans must agree byte for
byte before the Latinum recovery comparison runs.

For an inspector with an additional startup check, run `make ledger` and
`./out/dilithium start --with-ledger`. This runs the disposable Latinum
test on a private socket, checks for a successful result and exits the rig
before serving the page. The startup result applies only to EV-01.
The test uses an in-memory engine and store. It never contacts a real ledger.

## Limits

The [session contract](specs/session.md) describes one synthetic session,
one dedicated register and a fixed assignment. Inputs are bounded to 64 KiB.
Times are UTC seconds. Energy readings are cumulative whole Wh. Rates count
10^-7 GBP per kWh. The schedule example allocates 20 kWh across three slots
for an estimated £1.18, returned in units of 10^-10 GBP. No price forecast
can authorise a credit. Only the unmodified EV-01 facts produce the reference
wire format. Additional proposals stay local.

This is a stateless batch comparison. It does not retain raw input, control
devices, apply historical adjustments or operate a payment service.
See the [proof scope](proofs/README.md) for the model assumptions.
