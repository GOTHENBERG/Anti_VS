"""Behind the Curtain: modal foley for Anti_VS. Original, no samples or music reads.

Offline render. A row is a performance, not an oscillator preset. Trigger markers
describe the rhythm *inside* a gesture; layers never create new gameplay events.
Use scripts/generate_sfx.py for a clean staged export.
"""
from array import array
from math import sin, cos, exp, tau, tanh, sqrt
from pathlib import Path
import random
import sys

RATE = 44_100
# Partial ratios; lifetime; strength of the rubbed surface; contact softness.
SURFACES = {
    'silk': ((1., 1.47, 2.27), 14, 1.17, 6.7),
    'wood': ((1., 1.705, 2.634, 4.31), 20, .29, 3.6),
    'felt': ((1., 1.337, 2.814), 23, .86, 6.2),
    'bone': ((1., 1.548, 2.327, 3.23), 14, .33, 3.1),
    'brass': ((1., 1.016, 1.893, 2.73, 3.645), 40, .26, 5.2),
    'coil': ((1., 1.061, 2.323, 3.589), 12, .55, 3.4),
    'page': ((1., 1.323, 2.026), 11, 1.27, 3.7),
    'bowl': ((1., 1.009, 2.403, 4.51), 44, .25, 6.3),
    'glass': ((1., 1.006, 2.683, 3.937), 29, .27, 5.1),
    'horn': ((1., 1.986, 3.025, 4.207), 44, .33, 6.1),
    'reed': ((1., 1.993, 3.173, 4.813), 22, .54, 4.7),
    'skin': ((1., 1.482, 2.104, 2.403, 3.628), 32, .47, 4.3),
    'clay': ((1., 1.834, 2.455, 3.771), 18, .54, 4.9),
}

def score():
    rows = {}
    lines = Path(__file__).with_name("atelier.score").read_text(encoding="utf-8").splitlines()
    for line in lines:
        if not line or line.startswith("#"):
            continue
        name, key, material, form, f, a, b, ms, beats, copies = line.split()
        for n in range(int(copies)):
            target = name + ("_b" if n else "") + ".wav"
            if target in rows:
                raise ValueError(target)
            rows[target] = key, material, form, int(f), int(a), int(b), int(ms), tuple(map(int, beats.split(','))), bool(n)
    return rows


class Stage:
    def __init__(self, key, length, alternate):
        self.r = random.Random("velvet/backstage/01/" + key + ("B" if alternate else "A"))
        self.x = [0.] * round(length * RATE / 1000)

    def ribbon(self, t, amount, start, end, rise, decay, *, noise=0., lift=0., flutter=0., phase=0.):
        """Curved syphon: swept resonant band or a soft oscillator with mild flutter."""
        start_at = round(t * RATE / 1000)
        count = min(len(self.x) - start_at, int((rise + decay * 6.5) * RATE / 1000))
        if count < 1:
            return
        dt = 1000 / RATE
        fall = exp(-dt / decay)
        attack = exp(-dt / max(rise, 2.35))
        slope = exp(-dt / max(5., .48 * decay + rise))
        z1 = z2 = low = 0.
        a = d = k = 1.
        u = self.r.uniform
        vib = u(17., 28.) * tau / RATE
        for i in range(count):
            hz = end + (start - end) * k
            if flutter:
                hz *= 1. + flutter * sin(vib * i)
            w = tau / RATE * min(hz, 9540)
            if noise:
                # Moving two-pole bandpass. Suppress white air and the DC component.
                z = (1. - w * noise) * z1 + w * (u(-1, 1) - z2)
                z2 += w * z
                low += .33 * (z - low)
                z1 = z
                y = low * (2.75 * sqrt(noise)) / sqrt(.45 + w * 4.)
            else:
                phase += w
                y = sin(phase)
            self.x[start_at + i] += amount * y * (1. - a) * d * (1. + lift * (1 - k))
            k *= slope
            a *= attack
            d *= fall

    def strike(self, t, amount, mat, hz, life=1., bend=1.026, soft=1.):
        ratios, ring, grit, rise = SURFACES[mat]
        u = self.r.uniform
        for n, ratio in enumerate(ratios):
            f = hz * ratio * u(.996, 1.004)
            level = amount * (.68 ** n) / (1 + (f / 2110.) ** 2)
            if f < 5500:
                self.ribbon(t, level, f*bend, f, rise*soft, ring*life/(1+.21*n), phase=u(-.37,.54))
        self.ribbon(t, amount * grit, min(1980., 840.+hz), 355., 3.6, 12*life, noise=.78)

    def grains(self, at, amount, hz, count, spread):
        u = self.r.uniform
        for j in range(count):
            p = (j + u(0., 1.)) / count
            center = hz * u(.54, 1.28)
            self.ribbon(at+p*spread, amount*u(.45, 1.)*(1-.54*p), center, center*.65,
                        u(2.5, 6.), u(3., 11.), noise=.48)

    def finish(self, key, mat, target_rms):
        # A felt ceiling, a curtained alcove and a small high-pass before saturation.
        dry, hp, lp = [], 0., 0.
        for x in self.x:
            hp += .0069 * (x-hp)
            lp += .428 * (x-hp-lp)
            dry.append(lp)
        room = dry[:]
        for ms, gain in [(10.7,.090), (16.9,-.075), (27.4,.057), (35.6,-.044), (47.1,.028), (69.2,.021)]:
            j = round(RATE*ms/1000)
            for i in range(j,len(room)):
                room[i] += gain*dry[i-j]
        rms = sqrt(sum(x*x for x in room)/len(room))
        if not rms or not 0 < max(map(abs,room)) < 100:
            raise ValueError(key)
        drive = min(target_rms / rms, .88 / max(map(abs,room)))
        tint = 2350 if mat in ('page','glass','coil','reed','silk') else 1980
        k1 = 1. - exp(-tint*tau/RATE)
        k2 = 1. - exp(-4300*tau/RATE)
        a = b = 0.
        pcm = array('h')
        for i,x in enumerate(room):
            a += k1 * (.595*tanh(drive*x/.595)-a)
            b += k2 * (a-b)
            # Equal, soft opening and a silent tail; no clicks even in the "clock" cutoff.
            ramp = min(1., i/(.0073*RATE), (len(room)-i-1)/(.030*RATE))
            pcm.append(round(32767 * b * ramp*ramp*(3-2*ramp)))
        if sys.byteorder != 'little':
            pcm.byteswap()
        return pcm.tobytes()


def perform(cue):
    key, mat, form, body, high, low, length, beats, alt = cue
    s = Stage(key, length, alt)
    tap, air, crumbs = s.strike, s.ribbon, s.grains
    u = s.r.uniform
    call, build = key.startswith('Call'), key.startswith('Build')
    # A gesture in a velvet booth vs. a signature in the same material, sunk into parquet.
    if call:
        air(0,.88,235,1450,15,41,noise=.76)
        air(1,.21,133,382,17,41)
        tap(23,.22,'wood',363,.68)
    if build:
        tap(0,.65,'wood',199,1.23,1.11)
        tap(54,.51,'wood',225,.89)
        air(9,.35,1240,389,9,23,noise=.64)
        tap(83,.21,'brass',731,.68)
    ts = 50 if call else 111 if build else 0
    span = length-ts
    body *= .963 if alt else 1.
    high *= 1.057 if alt else 1.
    grit = SURFACES[mat][2]
    room = .95 if not call and not build else .74
    # Every foreground event has its own speed, rhythm, material and resonance.
    for j,offset in enumerate(beats):
        p = j/max(1,len(beats)-1)
        t = ts + offset*(u(.92,1.07) if alt else 1.)
        f = body*u(.963,1.033) * (1. - (.155 if form in ('break','rumble','pour') else .046)*p)
        g = room * (1. if j == 0 else u(.42,.73)) * (1 - .21*p)
        if form in ('fan','whirl','swirl','sweep','scoop'):
            tap(t, g*.44, mat, f, .8)
            air(t,g*(.94+grit*.44),high*(1-.24*p),low,10 if form=='sweep' else 6,span*.105,noise=.58)
            air(t,g*.19,f*1.38,f*.68,7,span*.095,flutter=.053)
        elif form in ('bubble','drop','pour'):
            tap(t,g*.32,mat,f)
            air(t+3,g*.64,f*.49,min(f*1.77,low*1.5),4,17 if form=='drop' else 26,flutter=.023)
            crumbs(t+4,g*.49,high,3,29)
        elif form in ('scatter','zip','rack','break'):
            if mat=='glass':
                tap(t,g*.43,mat,f*u(.71,1.33),.72,1.009)
                tap(t+5,g*.31,'glass',f*u(.83,1.42),1.14,1.003)
                air(t,.23*g,high*.7,high,3.,9.,noise=.36)
            else:
                tap(t,g*.64,mat,f*u(.8,1.38),.89,1.082)
            crumbs(t,g*.72,high,3,18)
            air(t,g*(.08 if mat=='glass' else .29),f*.85,low,2.9,10,flutter=.08)
        elif form in ('pull','sigh','bloom','glide','bell'):
            tap(t,g*(.79 if form=='bell' else .24),mat,f,3.34 if form=='bell' else 1.9 if form=='bloom' else .8,1.003)
            air(t,g*.42,high,low,18,span*.18,noise=.44)
        elif form in ('puff','flare','rumble','pulse'):
            tap(t,g*.44,mat,f,1.2,1.23)
            air(t,g*.41,f*1.47,low*.83,5,span*.094)
            air(t,g*1.18,high,low,9,span*.126,noise=.84)
            crumbs(t+4,g*.29,high,4,39)
        elif form in ('leaf','pluck','split'):
            tap(t,g*.71,mat,f,1.04,1.014)
            air(t,g*(.54+grit),high,low,4,21,noise=.47)
            if form=='pluck':
                air(t,.29*g,f*.751,f*.694,3.4,26,flutter=.011)
            else:
                crumbs(t,.56*g,high,6,44)
        elif form in ('knock','latch','close','clock','hinge','lock'):
            tap(t,g*.8,mat,f,1.12 if form=='knock' else .8)
            tap(t+7,.28*g,'wood' if mat!='wood' else 'felt',f*.63)
            air(t,.41*g,high,low,4,12,noise=.74)
        else:
            raise ValueError(form)
    # One slow shape connects the grains. No rhythmic loop or equal-tempered tune.
    if form in ('scoop','whirl','swirl'):
        air(ts+3,.32,body*.57,body*1.13,19,span*.19,flutter=.065)
        air(ts+span*.38,.25,body*1.15,body*.58,16,span*.125)
        air(ts+span*.32,.70,low,high,23,span*.15,noise=.42)
    if form in ('pull','sigh','bloom','glide'):
        d = span*.155
        air(ts,.47,body*.69,body*(1.23 if form=='pull' else 1.009),span*.112,d*1.49,flutter=.022)
        air(ts+4,.22,body*.746,body*(1.213 if form=='pull' else 1.021),span*.097,d*1.32,flutter=.018)
        if form=='pull':
            tap(ts+span*.58,.56,'felt',body*.75,.87)
        elif form=='glide':
            air(ts,.45,high,low,16,d*1.27,flutter=.014)
    if form in ('fan','flare','puff','leaf','sweep','break','rumble','scatter','zip'):
        air(ts,.48+grit*.24,high,low,span*.13,span*.16,noise=.64)
        if form in ('leaf','flare','rumble'):
            crumbs(ts,.36,high,13,span*.63)
    if form in ('bell','lock','latch','knock','pulse','hinge','rack'):
        tap(ts+beats[-1]+9,.27,'brass' if form!='bell' else 'felt',min(1088.,body*1.55),.84,1.01,1.65)
    if form in ('drop','pour','bubble'):
        air(ts,.53,high,low,span*.28,span*.18,noise=.3)
        air(ts,.18,body*.85,body*.57,span*.13,span*.23,flutter=.018)
    if form in ('close','clock'):
        air(ts,.56,high,low,span*.18,span*.2,noise=.66)
        tap(ts+span*.53,.23,'felt',body*.59,.65)
        start = round(RATE*(ts+span*.64)/1000)
        for n in range(start,len(s.x)):
            s.x[n] *= exp(-(n-start)/(.009*RATE))
    if mat=='page':
        for j,edge in enumerate((0.,.16,.43)):
            air(ts+span*edge, .84-.1*j, 1487-j*274, 2380-j*240, 8+7*j, span*.081, noise=.83)
            crumbs(ts+span*edge,.67,1661,9,span*.23)
    if form=='bell':
        for i,(hz,amp) in enumerate(((.497,.17),(1.221,.22),(2.336,.13),(2.931,.15),(3.737,.106))):
            air(ts+i*2,amp,body*hz*1.003,body*hz,8,span/(4.+i*.16))
    # Inlay. Very quiet pseudo-bowed partials, breathed harmonics and
    # finger noise differ by *action*, not just by base pitch. Nothing loops.
    # All instruments fall away before a musical interval can resolve.
    def bowed(at, hz, level, life=.24, spread=.009, sweep=1.):
        for j in (-1, 0, 1):
            p = hz * (1+j*spread)
            air(ts+at+abs(j)*4, level*(1-.35*abs(j)), p*sweep, p, span*.105,
                span*life, phase=u(-1,1), flutter=.004)
    if key in ('IceShards','ChainFrost','AbsoluteZero','BlizzardStorm','RunicPrism','SpatialShatter'):
        # Finger dipped into a glass; quiet, asymmetric ricochets.
        for j in range(5 if key in ('BlizzardStorm','SpatialShatter') else 3):
            delay = .13 + .164*j
            hz = body*(.83+u(.0,.72))
            tap(ts+delay*span,.41,'glass',hz,.91,1.003)
            crumbs(ts+delay*span,.30,1470,3,12)
        bowed(5,body*.74,.18,.31,.017)
    if key in ('SacredScriptures','InfernalLiturgy','Volley03','Volley11'):
        for j in range(4):
            t=ts+span*(.14+.165*j)
            air(t,.75,1900-j*127,1069+j*151,9,18,noise=.86)
            crumbs(t,.58,1341+j*159,8,span*.105)
        tap(ts+span*.65,.47,'wood',337,.61)
    if key in ('LightBastion','AegisOrbiters','InvincibleBastion','Cage','Carapace','HeroRage','Barrier'):
        # Rivets seat, while the lacquered plate gives a short low reply.
        tap(ts+span*.22,.41,'brass',body*1.57,1.21,1.002)
        air(ts+span*.46,.57,619,162,15,27,noise=.87)
        tap(ts+span*.55,.42,'wood',body*.93,.68)
    if key in ('HolyHammer','CelestialBow','StarfallBarrage','DivineBell','CathedralAura',
               'FaithBoomerang','HeavenlyJudgment','Evolve','ReviveDone','Phylactery','RiftClose'):
        bowed(9,body*1.47,.144,.29,.011)
        tap(ts+span*.31,.16,'brass',body*1.98,1.43,1.003)
        if key in ('CathedralAura','ReviveDone','RiftClose','Phylactery'):
            bowed(0,body*.468,.162,.37,.008,1.014)
            bowed(36,body*.92,.10,.31,.016,.996)
    if key in ('HoleWarn','HoleLive','Nova','SingularityOrb','EventHorizon','VoidRift','SingularityCollapse',
               'Twins','Absorb','AbyssalBeam','ApocalypseCascade','SoulPhantoms','BansheeWail'):
        # Tin-horn resonance passes through an iris rather than a pitched beep.
        reverse=key in ('HoleWarn','Absorb','VoidRift','SingularityOrb','SoulPhantoms')
        formant=318 if reverse else 248
        bowed(0,formant,.174,.31,.021,.67 if reverse else 1.61)
        bowed(31,formant*2.11,.082,.25,.014,.8 if reverse else 1.27)
        air(ts+span*.22,.57,172,904 if reverse else 311,32,span*.23,noise=.22)
        if key=='HoleWarn':
            tap(ts+span*.56,.19,'brass',511,1.75,1.)
        if key in ('Twins','Nova'):
            air(ts+span*.44,.54,1555,390,8,37,noise=.38)
    if key in ('ThunderstormWrath','Magma','Meteor','InfernalCataclysm','DoomsdayBarrage',
               'RiftBreach','ArmageddonStorm','Kamikaze05','NetherBlaze','FallingLuminary','FireAura'):
        # Grit separated from the bass; bass remains audible on small speakers
        # through its second, slightly bent resonance.
        for j in range(4):
            t=ts+span*(.075+.14*j)+u(-4.,4.)
            air(t,.52,502+119*j,191,15,span*.19,noise=.41)
            crumbs(t,.52,1409,5,span*.16)
        air(ts+span*.23,.25,238,85,26,span*.22,flutter=.055)
        if key=='Meteor':
            air(ts,.53,1344,172,38,118,noise=.24)
            tap(ts+span*.46,.46,'skin',131,1.91,1.28)
    if key in ('ChainLightning','ChainJump','StormGodWrath','ThunderOrb','ArcaneScepter','DeathRay'):
        for j in range(4):
            t=ts+span*(.115+j*.147)
            air(t,.33,1173,438,4,13,noise=.19)
            tap(t,.22,'coil',body*1.47,.68,1.2)
        if key in ('DeathRay','ArcaneScepter'):
            bowed(0,body*1.32,.14,.27,.019,.84)
    if key in ('ExecutionerAxe','WhirlwindCleaver','WindBlade','BladeSquall','BloodDaggers','BloodHarvest'):
        air(ts+2,.46,449,1460,span*.22,span*.26,noise=.41)
        air(ts+span*.39,.41,1110,430,7,span*.158,noise=.3)
        tap(ts+span*.41,.32,'brass',588,1.11,1.006)
    if key in ('Meditation','MeditationEnd','AstralCloak','BloodEmperorShroud','ReviveStart','ReviveBreak'):
        air(ts+span*.13,.64,414,660,23,span*.21,noise=.43)
        bowed(9,body*.64,.128,.24,.026,.942)
    if call:
        crumbs(0,.19,1260,8,51)
        air(1,.49,840,242,8,14,noise=.6)
    elif build:
        air(27,.37,949,522,9,24,noise=.3)
        tap(116,.36,'brass',622,.8,1.02)

    target = .111 if call or build else (.101 if mat in ('glass','coil','brass','page') else .119)
    if body < 205:
        target *= 1.09
    return s.finish(key, mat, target)
