"""Analyze explicit host/guest pairs from the timestamped Windows trial collector."""
import argparse
import hashlib
import json
import re
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path
from zipfile import ZipFile

from analyze_network_acceptance import quantiles


def read_trial(path):
    if path.suffix == '.zip':
        with ZipFile(path) as archive:
            meta = archive.read('trial.json')
            log = archive.read('game.log')
    else:
        meta = (path / 'trial.json').read_bytes()
        log = (path / 'game.log').read_bytes()
    text = log.decode('utf-8-sig')
    if 'iroh://' in text:
        raise ValueError(f'Room invitation in {path.name}')
    return json.loads(meta), text.splitlines(), hashlib.sha256(log).hexdigest()


def timestamp(line):
    return datetime.fromisoformat(line.split(maxsplit=1)[0])


def get_int(line, field):
    match = re.search(rf'\b{field}=(?:Some\()?([0-9]+)', line)
    return int(match[1]) if match else None


def take_values(lines, field):
    return [value for line in lines if (value := get_int(line, field)) is not None]


def events(lines):
    return [(timestamp(line), dict(re.findall(r'(\w+)=(\w+)', line)))
            for line in lines if '[wan11_3]' in line]


def bits_per_second(samples):
    """Compute offered good-interval rates without bridging reconnects or pauses."""
    total = seconds = 0
    for (before, btick, bbytes, broute), (after, atick, abytes, aroute) in zip(samples, samples[1:]):
        duration = (after - before).total_seconds()
        if 0 < duration <= 3 and broute == aroute and atick > btick and abytes >= bbytes:
            total += abytes - bbytes
            seconds += duration
    return {'mbit_per_s': round(total * 8 / seconds / 1e6, 3) if seconds else None,
            'offered_bytes': total, 'measured_seconds': round(seconds, 3)}


def elapsed_ms(start, end):
    return round((end - start).total_seconds() * 1000, 3)


def analyze(pair, root):
    gm, guest, gh = read_trial(root / pair['guest'])
    hm, host, hh = read_trial(root / pair['host'])
    if (gm['mode'], hm['mode']) != ('Join', 'Host') or gm['error']:
        raise ValueError(f'Invalid trial {pair["guest"]}')
    for key in ('exe_sha256', 'manifest_sha256', 'requested_policy'):
        if gm[key] != hm[key]:
            raise ValueError(f'Host and guest {key} differ for {pair["guest"]}')
    start = datetime.fromisoformat(gm['started_utc'])
    end = datetime.fromisoformat(gm['finished_utc'])
    host_hashes = [hh]
    if restart := pair.get('restarted_host'):
        rm, restarted_log, rh = read_trial(root / restart)
        if rm['mode'] != 'Host' or any(gm[k] != rm[k] for k in ('exe_sha256', 'manifest_sha256', 'requested_policy')):
            raise ValueError(f'Restarted host does not match {pair["guest"]}')
        host += restarted_log
        host_hashes.append(rh)
    window = sorted((line for line in host if start <= timestamp(line) <= end), key=timestamp)
    live = [line for line in guest if 'В игре' in line and get_int(line, 'tick') is not None]
    slots = set(take_values(live, 'guest'))
    if len(slots) > 1:
        raise ValueError('Pair includes multiple guest slots')
    slot = next(iter(slots), None)
    matched_host = []
    rate_samples = []
    for line in window:
        for match in re.finditer(r'guest=Some\((\d+)\) (.*?)(?= guest=Some\(| tick=|$)', line):
            if int(match[1]) != slot or 'ready=true disconnected=false' not in match[2]:
                continue
            route = re.search(r'\broute=(\S+)', match[2])[1]
            tick = get_int(line, 'tick')
            if tick is not None:
                rate_samples.append((timestamp(line), tick, get_int(match[2], 'tx_offered_bytes'), route))
            matched_host.append(line)
    if live and not matched_host:
        raise ValueError(f'No paired ready sample for {pair["guest"]}')
    recovery = []
    loss = None
    last_live = None
    for line in guest:
        if 'В игре' in line and get_int(line, 'tick') is not None:
            if loss is not None:
                recovery.append({'status_to_live_ms': elapsed_ms(loss, timestamp(line)),
                                 'last_live_to_live_ms': elapsed_ms(last_live, timestamp(line))})
                loss = None
            last_live = timestamp(line)
        elif 'восстановление' in line and last_live is not None and loss is None:
            loss = timestamp(line)

    ge = events(guest)
    he = events(window)
    host_actions = {(e['slot'], e['id'], e['kind'], e['accepted'])
                    for _, e in he if e['event'] == 'host_action'}
    action_results = defaultdict(list)
    rejected = Counter()
    for _, event in ge:
        if event['event'] != 'action_result':
            continue
        key = tuple(event[k] for k in ('slot', 'id', 'kind', 'accepted'))
        if key not in host_actions:
            raise ValueError(f'Unpaired command result for {pair["guest"]}: {key}')
        if event['accepted'] == 'true':
            action_results[event['kind']].append(int(event['elapsed_us']) / 1000)
        else:
            rejected[event['kind']] += 1
    ticks = [int(e['elapsed_us']) / 1000 for _, e in he if e['event'] == 'host_tick']
    queues = [[int(i) for i in raw.split(',')] for line in guest + window for raw in
              re.findall(r'queues_rx_tx_control_snapshot_base=\[([\d, ]+)\]', line)]
    routes = Counter(re.search(r'\broute=(\S+)', line)[1] for line in live)
    return {**pair, 'guest_log_sha256': gh, 'host_log_sha256': host_hashes, 'exe_sha256': gm['exe_sha256'],
            'guest_started_utc': gm['started_utc'], 'joined': bool(live), 'slot': slot,
            'actual_live_routes': dict(routes), 'host_ready_samples': len(matched_host),
            'join_sample_ms': elapsed_ms(start, timestamp(live[0])) if live else None,
            'outage_status_recovery': recovery,
            'state_age_ms': quantiles(take_values(live, 'snapshot_age_ms')),
            'rtt_ms': quantiles(take_values(live, 'rtt_ms')),
            'queue_drops_max': max(take_values(guest + window, 'queue_drops'), default=None),
            'queue_sampled_max': [max(q[i] for q in queues) for i in range(6)] if queues else [],
            'host_offered_traffic': bits_per_second(rate_samples),
            'host_tick_ms': {**quantiles(ticks), 'p99': sorted(ticks)[(99 * len(ticks) + 99) // 100 - 1] if ticks else None},
            'guest_projection_ms': [int(e['elapsed_us']) / 1000 for _, e in ge if e['event'] == 'initial_projection'],
            'guest_recovery_projection_ms': [int(e['elapsed_us']) / 1000 for _, e in ge if e['event'] == 'recovery_projection'],
            'command_confirmation_ms': {kind: quantiles(v) for kind, v in action_results.items()},
            'command_confirmation_samples_ms': dict(action_results),
            'commands_rejected': dict(rejected),
            'dash_physically_applied': sum(f'action=dash event=applied slot={slot} ' in line for line in window),
            'match_outcome_received': any(e['event'] == 'match_finished' for _, e in ge)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--root', type=Path, required=True)
    parser.add_argument('--pairs', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    pairs = json.loads(args.pairs.read_text(encoding='utf-8-sig'))
    if len({pair['guest'] for pair in pairs}) != len(pairs):
        raise ValueError('A guest cannot count twice')
    rows = [analyze(pair, args.root) for pair in pairs]
    grouped = {}
    for scenario in sorted({r['scenario'] for r in rows}):
        group = [r for r in rows if r['scenario'] == scenario]
        command_samples = defaultdict(list)
        for row in group:
            for kind, samples in row['command_confirmation_samples_ms'].items():
                command_samples[kind].extend(samples)
        grouped[scenario] = {'attempts': len(group), 'joined': sum(r['joined'] for r in group),
                             'join_sample_ms': quantiles([r['join_sample_ms'] for r in group if r['joined']]),
                             'outage_status_to_live_ms': quantiles([e['status_to_live_ms'] for r in group for e in r['outage_status_recovery']]),
                             'command_confirmation_ms': {kind: quantiles(values) for kind, values in command_samples.items()}}
    report = {'timing_note': 'Stock diagnostics are collector read times; only engine event elapsed_us is monotonic. Command result includes return trip.',
              'grouped': grouped, 'pairs': rows}
    args.output.write_text(json.dumps(report, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')
    print(json.dumps(grouped))


if __name__ == '__main__':
    main()
