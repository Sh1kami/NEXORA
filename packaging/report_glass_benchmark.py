"""Summarize matching PresentMon v1 and resource captures from one GTA scene."""
import argparse
import csv
import json
import math
import statistics
from collections import defaultdict
from pathlib import Path


PROFILES = ('ordinary', 'liquid', 'backdrop', 'adaptive')


def frames(path):
    swaps = defaultdict(list)
    with path.open(newline='', encoding='utf-8-sig') as source:
        reader = csv.DictReader(source)
        columns={name.casefold():name for name in (reader.fieldnames or [])}
        if not {'processid', 'swapchainaddress', 'msbetweenpresents'}.issubset(columns):
            raise ValueError(f'{path.name}: expected PresentMon v1 CSV')
        for row in reader:
            try:
                duration = float(row[columns['msbetweenpresents']])
            except (ValueError, TypeError):
                continue
            if math.isfinite(duration) and duration > 0:
                swaps[(row[columns['processid']], row[columns['swapchainaddress']])].append(duration)
    samples = sorted(max(swaps.values(), key=len, default=[]))
    if len(samples) < 60:
        raise ValueError(f'{path.name}: fewer than 60 frames on the dominant swap chain')

    def percentile(q):
        return round(samples[math.ceil(q * len(samples)) - 1], 2)

    worst_count = math.ceil(len(samples) * .01)
    return {
        'frames': len(samples),
        'fps': round(1000 / statistics.mean(samples), 2),
        'low_1_percent_fps': round(1000 / statistics.mean(samples[-worst_count:]), 2),
        'p95_ms': percentile(.95),
        'p99_ms': percentile(.99),
    }


def report(directory):
    baseline = frames(directory / 'game-only-gta.csv')
    result = {'game_only': baseline, 'profiles': {}}
    for profile in PROFILES:
        game = frames(directory / f'{profile}-gta.csv')
        ui = frames(directory / f'{profile}-ui.csv')
        game['fps_change_percent'] = round(100 * (game['fps'] / baseline['fps'] - 1), 2)
        game['low_1_percent_change'] = round(100 * (game['low_1_percent_fps'] / baseline['low_1_percent_fps'] - 1), 2)
        with (directory / f'{profile}-resources.json').open(encoding='utf-8-sig') as source:
            content = source.read().removeprefix('READY\n')
            resources = json.loads(content)
        result['profiles'][profile] = {'gta': game, 'ui': ui, 'resources': resources}
    return result


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    args = parser.parse_args()
    print(json.dumps(report(args.directory), indent=2))
