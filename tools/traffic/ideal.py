"""Rule-defined average endpoint demand, without packet samples or routing assumptions."""
import math


def expected(raw_rules, world, as_id, duration_s, statement=None):
    seats = world.get("map", [])
    sectors = raw_rules["world"]["ixps"]
    count = raw_rules["world"]["ases_per_sector"]
    own = next((s for s in seats if s["as_id"] == as_id), None)
    if (own is None or sectors < 4 or len(seats) != raw_rules["world"]["ases_per_world"]
            or len({s["as_id"] for s in seats}) != len(seats)
            or any(sum(s["sector"] == n for s in seats) != count for n in range(sectors))):
        raise ValueError("A complete world map with equal sector sizes is required for ideal demand")
    if duration_s is None or not math.isfinite(duration_s) or duration_s <= 0:
        raise ValueError("A complete positive meter duration is required for expected round volumes")
    sector = own["sector"]
    nearby = {(sector - 1) % sectors, (sector + 1) % sectors}
    traffic = raw_rules["traffic"]
    tiles = {}

    def cell(rate, home_rate, company_weight=0):
        if not all(math.isfinite(x) and x >= 0 for x in (rate, home_rate)):
            raise ValueError("Expected traffic rates must be finite and nonnegative")
        return {"mb": rate * duration_s, "mbps": rate, "home_mb": home_rate * duration_s,
                "company_weight": company_weight}

    for seat in seats:
        local = seat["sector"] == sector
        classes = {}
        for c in raw_rules["classes"]:
            name = c["name"]
            if local:
                if name == "Trading":
                    continue
                # Our company's traffic to this AS, plus its company to our homes.
                # The local home/company pair is the SAME traffic, counted once.
                rate = traffic["company"][name] * (2 if name == "Calls" else 1) / count
                classes[name] = cell(rate * (1 if seat["as_id"] == as_id else 2), rate, 1 / count)
            elif name == "Trading":
                classes[name] = cell(2 * traffic["company"][name] / (len(seats) - count), 0,
                                     1 / (len(seats) - count))
            elif name in traffic["homes_to_other_sectors"]:
                group_size = (2 if seat["sector"] in nearby else sectors - 3) * count
                # Half the offered rate in each distance group, plus equal return.
                rate = traffic["homes_to_other_sectors"][name] / group_size
                classes[name] = cell(rate, rate)
        tiles[str(seat["as_id"])] = classes
    tiles["100"] = {name: cell(rate, rate) for name, rate in traffic["external"].items()}

    homes, companies = {}, {}
    for c in raw_rules["classes"]:
        homes[c["name"]] = sum(t.get(c["name"], {}).get("home_mb", 0) for t in tiles.values()) * c["home_price_per_mb"]
        companies[c["company"]] = c["company_contract_per_sector"] / count
    ceilings = {c["company"]: c["company_contract_per_sector"] for c in raw_rules["classes"]}
    fixed_rivals = {}
    statement = statement or {}
    for company, contract in ceilings.items():
        q = statement.get("q", {}).get(company)
        paid = statement.get("companies", {}).get(company)
        # R10: paid = contract * q^2 / (q^2 + sum(rival q^2)).
        # Zero own q/payment cannot identify the rivals' denominator.
        if (isinstance(q, (int, float)) and math.isfinite(q) and 0 < q <= 1
                and isinstance(paid, (int, float)) and math.isfinite(paid) and 0 < paid <= contract):
            rivals = q * q * (contract / paid - 1)
            fixed_rivals[company] = contract / (1 + rivals) if rivals <= count - 1 + 1e-8 else None
        else:
            fixed_rivals[company] = None
    total = sum(c["mbps"] for t in tiles.values() for c in t.values())
    model = {"tiles": tiles, "duration_s": duration_s, "duration_source": "contiguous meter windows from 0 s",
            "total_mbps": total, "total_mb": total * duration_s,
            "income": {"homes": homes, "companies": companies},
            "company_scenarios": {"equal": companies, "fixed": fixed_rivals, "ceiling": ceilings},
            "gross_income": sum(homes.values()) + sum(companies.values()),
            "source": "rules.json traffic and classes; saved world map for sector membership",
            "provisional": raw_rules.get("provisional"),
            "assumptions": [
                "Published mean rates, with perfect on-time delivery; these are expected volumes, not a sampled round or a delivery forecast.",
                "Company Web/Video/Calls split equally among all four sector ASes and both towns. Calls returns equally. Trading splits equally outside the sector in both directions.",
                "Home Web/Video splits half to the two nearby sectors, half to the far sectors, with equal return traffic. External content is inbound through Tier-1 only.",
                "Only traffic involving our homes or company sites is counted. Local home/company packets count once; transit and control traffic are excluded.",
                "The equal-share scenario sets all sector ASes to q=1, giving each 25% of every company contract. Home and company payments may apply to the same packet and remain separate income streams.",
                "Company dollars on the map allocate the chosen contract share across that company's rule-defined counterpart traffic. This is an accounting allocation, not marginal dollars earned by a destination or a per-Mb price.",
                "Our perfect-delivery scenario sets our company q to 1 while holding the sum of rivals' q squared at the value inferred from this round's statement. Rivals can change; this is conditional, not a forecast. Zero q or zero payments leave it unknown.",
                "The full-contract ceiling assumes our q=1 and every rival q=0; it is a mathematical bound, not an attainable plan.",
                "Gross customer income excludes Tier-1 fees and settlements. No routes, capacity limits, intentional filtering, caches or failures are modeled.",
            ]}
    model["opportunity"] = opportunity(model, raw_rules, statement)
    return model


def opportunity(model, raw_rules, statement):
    """Income headroom; geographic allocation is an explicit demand-model assumption."""
    rows, unknown = [], []
    tiles = {key: {} for key in model["tiles"]}
    income = {"homes": {}, "companies": {}}
    for c in raw_rules["classes"]:
        name, company, price = c["name"], c["company"], c["home_price_per_mb"]
        home_paid = statement.get("homes", {}).get(name)
        offered = statement.get("offered_mb", {}).get(name)
        home_cap = offered * price if isinstance(offered, (int, float)) else None
        if price == 0:
            home_paid, home_cap = 0, 0
        company_paid = statement.get("companies", {}).get(company)
        company_cap = model["company_scenarios"]["fixed"][company]
        gaps = {}
        for kind, label, paid, cap in [("homes", name, home_paid, home_cap),
                                       ("companies", company, company_paid, company_cap)]:
            valid = (isinstance(paid, (int, float)) and math.isfinite(paid) and paid >= 0
                     and isinstance(cap, (int, float)) and math.isfinite(cap) and cap >= paid - 1e-6)
            gap = max(0, cap - paid) if valid else None
            gaps[kind] = gap
            income[kind][label] = gap
            rows.append({"kind": kind, "class": name, "label": label, "earned": paid,
                         "ceiling": cap if valid else None, "headroom": gap,
                         "captured": paid / cap if valid and cap > 0 else None})
            if not valid:
                unknown.append(f"{label} {kind}")
        home_total = sum(t.get(name, {}).get("home_mb", 0) for t in model["tiles"].values())
        for key, classes in model["tiles"].items():
            if name not in classes:
                continue
            cell = classes[name]
            tiles[key][name] = {"mb": cell["mb"],
                               "home_dollars": None if gaps["homes"] is None else gaps["homes"] * cell["home_mb"] / home_total if home_total else 0,
                               "company_dollars": None if gaps["companies"] is None else gaps["companies"] * cell["company_weight"]}
    rows.sort(key=lambda row: (row["headroom"] is None, -(row["headroom"] or 0), row["label"]))
    return {"tiles": tiles, "rows": rows, "income": income, "unknown": unknown,
            "known_headroom": sum(row["headroom"] or 0 for row in rows),
            "tier1_fee": statement.get("tier1_fee"),
            "assumptions": [
                "Home headroom is this round's offered home Mb times its class price, minus actual home income. It includes intentional drops; recovering it may cost more in fees than it earns.",
                "Company headroom sets our q to 1 and holds rivals' q-squared sum inferred from this statement fixed. These gains are conditional, not forecasts or net profit.",
                "Tower locations allocate each class's home headroom by rule-defined home demand and company headroom by its expected counterpart traffic. The statement does not identify which destination caused the loss; confirm with replay and meter evidence.",
                "A small income gap means delivery already captures most of this income ceiling; it does not rule out fee savings. Tier-1 spending is shown separately and is not added to income headroom.",
            ]}
