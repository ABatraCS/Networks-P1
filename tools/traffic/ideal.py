"""Rule-defined average endpoint demand, without packet samples or routing assumptions."""
import math


def expected(raw_rules, world, as_id, duration_s):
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

    def cell(rate, home_rate):
        if not all(math.isfinite(x) and x >= 0 for x in (rate, home_rate)):
            raise ValueError("Expected traffic rates must be finite and nonnegative")
        return {"mb": rate * duration_s, "mbps": rate, "home_mb": home_rate * duration_s}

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
                classes[name] = cell(rate * (1 if seat["as_id"] == as_id else 2), rate)
            elif name == "Trading":
                classes[name] = cell(2 * traffic["company"][name] / (len(seats) - count), 0)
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
    total = sum(c["mbps"] for t in tiles.values() for c in t.values())
    return {"tiles": tiles, "duration_s": duration_s, "duration_source": "contiguous meter windows from 0 s",
            "total_mbps": total, "total_mb": total * duration_s,
            "income": {"homes": homes, "companies": companies},
            "gross_income": sum(homes.values()) + sum(companies.values()),
            "source": "rules.json traffic and classes; saved world map for sector membership",
            "provisional": raw_rules.get("provisional"),
            "assumptions": [
                "Published mean rates, with perfect on-time delivery; these are expected volumes, not a sampled round or a delivery forecast.",
                "Company Web/Video/Calls split equally among all four sector ASes and both towns. Calls returns equally. Trading splits equally outside the sector in both directions.",
                "Home Web/Video splits half to the two nearby sectors, half to the far sectors, with equal return traffic. External content is inbound through Tier-1 only.",
                "Only traffic involving our homes or company sites is counted. Local home/company packets count once; transit and control traffic are excluded.",
                "All sector ASes have q=1 for ideal company income, giving equal 25% shares. Home and company payments may apply to the same packet and remain separate income streams.",
                "Gross customer income excludes Tier-1 fees and settlements. No routes, capacity limits, intentional filtering, caches or failures are modeled.",
            ]}
