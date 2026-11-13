# Company contract share: earned = contract * q^2 / (q^2 + others), others = sum of rivals' q^2.
def others_q2(contract: float, earned: float, q: float) -> float | None:
    if q == 0 or earned == 0:
        return None
    return q * q * (contract / earned - 1)


def _earnings(contract: float, q: float, others: float) -> float:
    total = q * q + others
    return contract * q * q / total if total > 0 else 0.0


def gain_for_dq(contract: float, q: float, others: float, dq: float = 0.1) -> float:
    return _earnings(contract, min(q + dq, 1.0), others) - _earnings(contract, q, others)
