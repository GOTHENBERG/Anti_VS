"""Compare v5/v6 LAN runs and replay their delivery clocks over recorded 20 Hz combat motion."""
import argparse
import json
import math
from pathlib import Path


def records(path, tag):
    return [json.loads(line.split(tag, 1)[1]) for line in path.read_text(encoding="utf-8-sig").splitlines() if tag in line]


def p95(values):
    return sorted(values)[math.ceil(0.95 * len(values)) - 1]


def replay(truth, arrivals, window, extra, interrupted):
    # Endpoints use host tick coordinates. The oracle is interpolated between 20 Hz
    # samples, except at a discontinuity where the host steps to the new position.
    by_time = {when: (tick, seq) for when, tick, seq in arrivals}
    old_tick = None
    prev = None
    prev_oracle = None
    moving = frozen = 0
    errors, corrections = [], []
    def rendered(at):
        elapsed = max(0, at - received)
        alpha = min(elapsed / duration, 1) if duration else 1
        if duration and elapsed > duration:
            alpha += min(extra, elapsed - duration) / host_interval
        return tuple(a + alpha*(b-a) for a,b in zip(start,end))
    for now in range(0, 24001, 10):
        if interrupted and 5000 <= now < 17500:
            old_tick = prev = prev_oracle = None
            continue
        before = rendered(now) if old_tick is not None else None
        if now in by_time:
            tick, _ = by_time[now]
            if interrupted and now >= 17500 and tick*50 < 17500:
                continue
            x,y,dash,inv,hp = truth[tick]
            point = (x,y)
            if old_tick != tick:
                continuous = old_tick is not None and 0 < tick-old_tick <= 4
                host_interval = 50*(tick-old_tick) if continuous else 0
                continuous = continuous and math.dist(end,point)<=140 and dash<=truth[old_tick][2] and inv<=truth[old_tick][3] and (hp>0)==(truth[old_tick][4]>0)
                start = end if continuous else point
                end, received = point, now
                duration = (host_interval if window == "auto" else window) if continuous else 0
                if before and now>=1500:
                    corrections.append(math.dist(before, rendered(now)))
            old_tick = tick
        if old_tick is None or now<1500 or now-received>=3000:
            prev = prev_oracle = None
            continue
        i = now//50
        t, u = truth[i], truth[min(i+1,480)]
        phase = (now%50)/50 if u[2]<=t[2] and u[3]<=t[3] and math.dist(t[:2],u[:2])<=140 else 0
        oracle = tuple(a+phase*(b-a) for a,b in zip(t[:2],u[:2]))
        point = rendered(now)
        errors.append(math.dist(point,oracle))
        if prev is not None and math.dist(prev_oracle,oracle)>0.001:
            moving += 1
            frozen += math.dist(prev,point)<0.001
        prev, prev_oracle = point,oracle
    return errors,corrections,frozen,moving


def main(directory):
    capture = directory/'captures.log'
    pairs = records(capture,'codec12=')
    motion = records(capture,'motion12=')
    assert len(pairs)==482 and len(motion)==962
    out = {'codec':{},'matrix':{},'live':{},'smoothing':{}}
    for spread in (False,True):
        rows = [r for r in pairs if r['spread']==spread and r['tick']>=20]
        assert len(rows) == 231
        out['codec'][str(spread)] = {
            'bytes':[sum(r['bytes'][i] for r in rows) for i in range(4)],
            'encode_us_p95':[p95([r['enc_ns'][i]/1000 for r in rows]) for i in range(3)],
            'decode_us_p95':[p95([r['dec_ns'][i]/1000 for r in rows]) for i in range(3)],
            'visible_removed_max':max(r['visible_removed'] for r in rows),
            'error_max':max(r['max_error'] for r in rows),'positions':sum(r['positions'] for r in rows)}
    for log in ('captures.log','key-loss.log','direct.log'):
        assert 'test result: ok. 1 passed' in (directory/log).read_text(encoding='utf-8-sig'), log
    traces=[]
    for mode in ('full','delta'):
        matrix = {}
        live = []
        for rep in range(1,4):
            path=directory/f'matrix-{mode}-{rep}.log'
            assert 'test result: ok. 1 passed' in path.read_text(encoding='utf-8-sig')
            metrics, clocks = records(path,'audit_11_3_metrics='), records(path,'audit12_trace=')
            assert len(metrics)==len(clocks)==12
            if mode=='full' and rep==1: traces=list(zip(metrics,clocks))
            for m,c in zip(metrics,clocks):
                assert m['join_attempts'] == m['join_successes'] == m['guests']
                assert m['partial_snapshot_peak'] <= 3
                assert bool(c['key_bytes']) == (mode == 'delta')
                key=f"{m['guests']}/{m['loss_percent']}/{m['seed'] or 0}"
                matrix.setdefault(key,[]).append(dict(age=p95(m['view_age_ms']),command=p95(m['action_apply_ms']),
                    mbps=m['host_offered_bytes']/3e6,ready=m['recovery_ready_ms'],base=m['recovery_base_ms'],
                    joins=m['join_successes'],queue=m['router_pending_peak'],partial=m['partial_snapshot_peak'],
                    total_datagrams=m['sent_packets'],min_mobs=c['min_visible'],end_counts=c['counts'],
                    upstream_bytes=c['upstream'],fragments=c['fragments'],key_bytes=c['key_bytes'],key_ack_bytes=c['key_ack_bytes']))
            scenes=[json.loads(s) for s in (directory/f'live-{mode}-{rep}.jsonl').read_text().splitlines()]
            cases=[s for s in scenes if s['kind']=='case']
            assert len(cases)==2 and all(s['passed'] for s in cases)
            for s in cases:
                live.append(dict(spread=s['spread'],mbps=8*s['replication']['host_bytes']/s['seconds']/1e6,
                    tick95=s['tick_p95_ms'],tick99=s['tick_p99_ms'],tick=s['ticks'],
                    deltas=s['replication']['deltas'],retained=s['replication']['retained_bytes'],age=s['replication']['age_p95_ms'],
                    kbit_per_tick=8*s['replication']['host_bytes']/s['ticks']/1000,
                    min_updates=min(p['updates'] for p in s['peers'])))
        assert len(matrix) == 12 and all(len(v)==3 for v in matrix.values())
        out['matrix'][mode]=matrix
        out['live'][mode]=live
    assert out['matrix']['full'].keys() == out['matrix']['delta'].keys()
    for window,extra in [('auto',0),(50,0),(75,0),(100,0),(150,0),(75,50),(100,50),(100,100)]:
        pooled={}
        for spread in (False,True):
            truth={r[1]:r[2:] for r in motion if r[0]==spread}
            paths=[(arrivals, index == m['guests']-1,'burst' if m['seed'] else 'loss')
                   for m,g in traces for index,arrivals in enumerate(g['deliveries'])]
            paths.append(([(i*100+20,i*2,i) for i in range(240)],False,'steady'))
            for arrivals,interrupted,kind in paths:
                errors,jumps,frozen,moving=replay(truth,arrivals,window,extra,interrupted)
                acc=pooled.setdefault(kind,[[],[],0,0])
                acc[0].extend(errors)
                acc[1].extend(jumps)
                acc[2]+=frozen
                acc[3]+=moving
        out['smoothing'][f'{window}/{extra}']={k:[p95(e),p95(j),100*f/m,len(e),max(j)] for k,(e,j,f,m) in pooled.items()}
    (directory/'results.json').write_text(json.dumps(out,indent=2)+'\n',encoding='utf-8')


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path)
    main(parser.parse_args().directory)
