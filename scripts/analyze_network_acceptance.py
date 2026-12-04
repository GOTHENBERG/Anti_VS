"""Summarize 11.3 measurements without treating untimed field logs as timed trials."""
import argparse
import hashlib
import json
import math
import re
from pathlib import Path


def quantiles(values):
    values = sorted(values)
    if not values:
        return {"n": 0, "p50": None, "p95": None, "max": None}
    return {"n": len(values), **{f"p{p}": values[max(0, math.ceil(len(values)*p/100)-1)]
                                for p in (50, 95)}, "max": values[-1]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lan-log', type=Path, required=True)
    parser.add_argument('--field-directory', type=Path, required=True)
    parser.add_argument('--live-reports', type=Path, nargs='+', required=True)
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    lines = args.lan_log.read_text(encoding='utf-8-sig').splitlines()
    assert any('test result: ok.' in s for s in lines), 'LAN acceptance did not pass'
    raw = [json.loads(s.split('audit_11_3_metrics=', 1)[1]) for s in lines if 'audit_11_3_metrics=' in s]
    assert len(raw) == 34, f'Expected 34 metric records, got {len(raw)}'
    unique = {}
    for row in raw:
        key = tuple(row[k] for k in ('guests', 'loss_percent', 'adaptive', 'parity', 'seed'))
        if key in unique:
            # Repeating the same configured loss seed is not an independent attempt.
            continue
        unique[key] = row
    rows = list(unique.values())
    lan = []
    for row in rows:
        assert row['join_attempts'] == row['join_successes'] == len(row['join_ready_ms'])
        lan.append({**{k:v for k,v in row.items() if not isinstance(v,list)},
                    **{k:quantiles(v) for k,v in row.items() if isinstance(v,list)},
                    'host_offered_mbps': row['host_offered_bytes']*8/row['duration_ms']/1000})
    field = []
    for mode, route in [('relay','relay'), ('auto','direct'), ('vpn','LAN')]:
        for side, name in [('host', f'{mode}-host.stderr.log'), ('guest', f'notebook-{mode}-guest.log')]:
            path = args.field_directory/name
            text = path.read_text(encoding='utf-8-sig',errors='replace')
            assert 'iroh://' not in text, 'Room capability in diagnostic log'
            samples = [s for s in text.splitlines() if f'route={route}' in s
                       and ('ready=true' in s if side=='host' else 'В игре' in s)]
            assert samples, f'No successful samples in {name}'
            values = lambda pattern: [int(n) for s in samples for n in re.findall(pattern,s)]
            queues = [[int(n) for n in match.split(',')] for s in samples for match in
                      re.findall(r'queues_rx_tx_control_snapshot_base=\[([\d, ]+)\]',s)]
            field.append({'mode':mode, 'observed_route':route, 'side':side,
                          'source':name,'source_sha256':hashlib.sha256(path.read_bytes()).hexdigest(),
                          'sample_count':len(samples), 'rtt_ms':quantiles(values(r'rtt_ms=Some\((\d+)\)')),
                          'state_age_ms':quantiles(values(r'snapshot_age_ms=Some\((\d+)\)')),
                          'tx_offered_bytes_counter_max':max(values(r'tx_offered_bytes=(\d+)')),
                          'rx_bytes_counter_max':max(values(r'rx_bytes=(\d+)')),
                          'queue_drops_counter_max':max(values(r'queue_drops=(\d+)')),
                          'queue_depth_sampled_max':[max(q[i] for q in queues) for i in range(6)],
                          'join_base_ms':None, 'recovery_ms':None,
                          'note':'Untimed historical log; sampled quantiles, not time-weighted. No precise join/recovery/action latency or bitrate.'})
    live = [json.loads(s) for p in args.live_reports for s in p.read_text(encoding='utf-8-sig').splitlines()]
    live = [r for r in live if r['kind']=='case']
    assert len(live)==72 and all(r['passed'] for r in live)
    report = {'quantile_method':'nearest rank; n is reported; duplicates of controlled scenarios removed',
              'lan_source_sha256':hashlib.sha256(args.lan_log.read_bytes()).hexdigest(),
              'lan_raw_records':len(raw),'lan_unique_scenarios':len(rows),
              'lan_join_attempts':sum(r['join_attempts'] for r in rows),
              'lan_join_successes':sum(r['join_successes'] for r in rows),
              'lan_recovery_base_ms':quantiles([r['recovery_base_ms'] for r in rows]),
              'lan_recovery_ready_ms':quantiles([r['recovery_ready_ms'] for r in rows]),
              'lan':lan,'field':field,
              'live':{'cases':len(live),'origin':'11.2 historical repeated live host matrices',
                      'max_case_tick_p95_ms':max(r['tick_p95_ms'] for r in live),
                      'max_case_tick_p99_ms':max(r['tick_p99_ms'] for r in live)}}
    args.output.write_text(json.dumps(report,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:v for k,v in report.items() if k not in ('lan','field')},ensure_ascii=False))


if __name__=='__main__':
    main()
