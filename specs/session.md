# Metered session contract, revision 1

One input covers one synthetic vehicle on one dedicated connector import
register. Preserve the input as received for audit. Every reading must bind to
the session and register. Sort by device sequence after collapsing identical
redeliveries. Require contiguous sequence numbers from one, increasing UTC
seconds, nondecreasing cumulative Wh, an explicit open and a final close.
A gap or missing boundary is incomplete. Refuse conflicting identities,
resets, invalid scope and ambiguous boundaries. A zero delta has no effect.
A reconnect or battery percentage alone cannot close a session.

For each pair of adjacent readings use the difference in Wh. Emit a positive
delivery in scale-seven kWh units. For credit require an eligible assignment
covering the entire session and a single confirmed rate covering each interval.
A tariff change requires a boundary reading. Missing or overlapping prices,
forecast rates, or an unassigned instant leave reimbursement unresolved.
Sum Wh times scale-seven GBP per kWh in checked integer arithmetic and divide
by 1000 once. Never round a nonintegral result. Preserve metered delivery if
pricing is unresolved. An explicit exclusion prevents credit.

EV-01 uses one fixed assignment and one tariff for the entire interval and
the public ledger comparison format. All other sessions use the extended
evidence digest and remain local proposals. An altered historical measurement
requires review. No command may silently replace a settled plan.

For scheduling, use disjoint UTC slots with equal duration and explicit Wh
capacity before departure. Prefer the lowest nonnegative price, breaking ties
by start time. Refuse insufficient capacity. Forecast prices may guide a
schedule only. No schedule can authorise a ledger posting.
