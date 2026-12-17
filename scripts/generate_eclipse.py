"""Theatre of the Eclipse / Театр затмения: original runtime pixel art.

No source bitmaps, network, fonts, or gameplay RNG. Each sprite is drawn from
its own silhouette and glass facets. Coordinates use a 32×32 design grid
unless a different one is passed. Staging is deliberately non-destructive.
"""
import argparse
import math
import random
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter
from asset_output import parse_generation_args

INK = "#0b0a20"
COAL = "#191634"
SLATE = "#353455"
IVORY = "#fff0c3"
GILT = "#ffcc64"
BRASS = "#b7763f"
BONE = "#d5c4a2"
PEARL = "#fffbd9"
TEAL = "#4df5dc"
RUBY = "#f34a43"
PRISM = ("#33245f", "#6b43b6", "#aa78fa", "#dbbcff")
TIDE = ("#164055", "#22778d", "#5de3e5", "#d7ffff")
EMBER = ("#7e1e35", "#ea4334", "#ff9d2e", "#fff2a3")
WINE = ("#661431", "#a72549", "#f55052", "#ffad69")
STEEL = ("#28304a", "#4f607d", "#9fbed1", "#f5eee2")


class Glass:
    def __init__(self, size=32, grid=32):
        w, h = size if isinstance(size, tuple) else (size, size)
        gw, gh = grid if isinstance(grid, tuple) else (grid, grid)
        self.im = Image.new("RGBA", (w, h))
        self.d = ImageDraw.Draw(self.im)
        self.sx, self.sy = (w-1)/(gw-1), (h-1)/(gh-1)

    def xy(self, x, y):
        return round(x*self.sx), round(y*self.sy)

    def points(self, pts):
        return [self.xy(x, y) for x, y in zip(pts[::2], pts[1::2])]

    def p(self, c, *pts):
        self.d.polygon(self.points(pts), fill=c)

    def l(self, c, *pts, w=1):
        self.d.line(self.points(pts), fill=c, width=max(1, round(self.sx*w)))

    def dot(self, x, y, c):
        self.d.point(self.xy(x, y), fill=c)

    def disc(self, x, y, r, c):
        self.d.ellipse([self.xy(x-r, y-r), self.xy(x+r, y+r)], fill=c)

    def gem(self, x, y, a, b, c, light=None):
        self.p(c, x-a,y, x,y-b, x+a,y, x,y+b)
        if light:
            self.p(light, x-a,y, x,y-b, x,y+b)

    def spark(self, x, y, r, c):
        self.p(c, x-r,y, x-1,y-1, x,y-r-1, x+1,y-1, x+r,y,
               x+1,y+1, x,y+r+1, x-1,y+1)

    def eye(self, x, y, r, c, iris=GILT):
        b = max(2, round(r*.54))
        self.p(INK, x-r-1,y, x,y-b-1, x+r+1,y, x,y+b+1)
        self.gem(x,y,r,b,c)
        self.disc(x,y,b-1,iris)
        self.l(INK, x,y-b+1, x,y+b-1)
        if r > 5:
            self.dot(x-1,y-1,PEARL)

    def pair(self, c, *pts, axis=15.5):
        self.p(c, *pts)
        self.p(c, *(axis*2-v if i%2 == 0 else v for i,v in enumerate(pts)))

    def rosette(self, x, y, r, dark, mid, light, petals=12):
        for i in range(petals):
            a = math.tau*i/petals
            def q(k, offset=0):
                return x+math.sin(a+offset)*r*k, y-math.cos(a+offset)*r*k
            self.p(mid if i%2 else dark, *q(.26), *q(.69,-2.6/petals),
                   *q(1 if i%2 == 0 else .87), *q(.69,2.6/petals))
            self.l(light, *q(.69,-2.6/petals), *q(1 if i%2 == 0 else .87))
        self.disc(x,y,r*.56,light)
        self.disc(x,y,r*.56-1,INK)

    def finish(self, width=1):
        if not width:
            return self.im
        # Lead came on the outside, never a filter on the inner facets.
        border = Image.new("RGBA", self.im.size, INK)
        border.putalpha(self.im.getchannel("A").filter(ImageFilter.MaxFilter(2*width+1)))
        return Image.alpha_composite(border, self.im)


def knight(frame, walk):
    """The hand holding the shield is below the visor in every pose."""
    g = Glass((32,48), (32,48))
    STEEL = ("#302333", "#684451", "#c49369", "#ffedcb")
    GILT, BRASS, PEARL = "#efb562", "#9d5b3c", "#fff1c6"
    TEAL = "#ce6a4d"
    p, l = g.p, g.l
    step = (1,0,-1,0)[frame] if walk else 0
    lift = (0,-1,0,1)[frame] if walk else 0
    a = (1,0,1,0)[frame] if walk else (0,0,-1,0)[frame]
    lean = 2 if walk else 0
    # Backlit cloak in three folds; a deep, moving notch between the tails.
    tail = (2,0,1,3)[frame]
    p("#721a38", 14,15+a, 21,28, 20,42, 12,39, 8,43-tail, 8,37, 1,40-tail, 7,23)
    p("#b33d46", 12,17+a, 8,31, 2,38-tail, 8,25)
    p("#f3894f", 8,34, 2,38-tail, 5,34-tail)
    p("#bb2644", 13,27, 11,38, 9,40-tail)
    # Front contact, passing, back contact, passing. A planted foot travels
    # 14 source pixels in two poses. The free boot tucks behind its knee.
    for side in (1,-1):
        up = max(0,side*lift)*5
        dx = side*step*7 if walk else side*6
        x = 16 + dx - up
        y = 45-up
        knee = x+1+up
        l(INK, 16+side*3,29+a, knee,36-up, x,y-1, w=7)
        l(STEEL[1] if side==1 else STEEL[2],16+side*3,29+a,knee,36-up,x,y-1,w=4)
        p(STEEL[0],x-2,y-5,x+1,y-4,x+4,y-1,x+4,y,x-3,y)
        l(GILT if side==-1 else BRASS,x-2,y-5,x+1,y-4)
        l(STEEL[3],x-1,y-2,x+2,y-1)
    x = 16+lean
    # Tassets and greatcoat.
    p(INK,9,19+a,x+8,17+a,26,34+a,19,32+a,16,37,11,33,6,34)
    p(STEEL[1],10,22+a,x+7,19+a,24,32+a,18,30,16,34,11,31,8,32)
    p(IVORY,x-1,23,20,29,16,34,14,29)
    p("#ad2a43",13,25,17,26,15,33,12,30)
    l(GILT,10,25,21,26,w=2)
    # Three-point cuirass, pauldrons, a golden collar.
    p(STEEL[2],x-8,15+a,x+7,14+a,x+9,19+a,x+3,24+a,x-4,22+a)
    p(PEARL,x-3,17+a,x+7,16+a,x+4,23+a)
    p(STEEL[0],x-10,13+a,x-4,14+a,x+1,21+a,x-9,25+a,x-13,22+a)
    p(GILT,x-10,14+a,x-5,15+a,x-1,20+a,x-10,22+a,x-12,21+a)
    p(IVORY,x-9,15+a,x-4,17+a,x-9,19+a,x-12,20+a)
    l(BRASS,x-8,14+a,x,19+a,x+8,15+a,w=2)
    g.gem(x+1,20+a,2,3,TEAL,PEARL)
    # A mitre with a split solar crown and slit of pure sun.
    p(INK,x-8,7+a,x-5,4+a,x+7,4+a,x+9,9+a,x+7,15+a,x+2,18+a,x-6,14+a)
    p(STEEL[1],x-7,7+a,x-4,4+a,x+7,5+a,x+7,14+a,x+2,16+a,x-5,13+a)
    p(STEEL[3],x-5,5+a,x+4,3+a,x+8,8+a,x+1,10+a,x-5,7+a)
    p(GILT,x-10,2+a,x-4,6+a,x-1,1+a,x+2,6+a,x+7,2+a,x+5,8+a,x-6,9+a)
    p(PEARL,x-8,4+a,x-4,6+a,x-1,2+a,x,6+a,x-4,7+a)
    p(INK,x-4,9+a,x+8,8+a,x+7,12+a,x+2,16+a,x,12+a)
    l("#fff9a6",x,10+a,x+7,9+a)
    l(IVORY,x-5,10+a,x-5,13+a,x+1,16+a)
    l(GILT,x+5,9+a,x+4,14+a)
    return g.finish()


def skeleton(elite):
    g = Glass(36 if elite else 32)
    p,l = g.p,g.l
    for s in (-1,1):
        l(BONE,14,20,14+s*4,24,13+s*6,29,w=2)
        l(IVORY,13+s*6,29,16+s*6,29)
    p(COAL,9,10,19,11,23,22,16,20,12,24,6,22)
    p("#7a3555",10,12,6,22,13,18)
    for y in (15,18,21):
        l(BONE,10,y,14,y+1,18,y-1)
    l(IVORY,14,13,14,22)
    p(BONE,6,7,10,3,17,3,21,6,20,12,17,13,16,15,11,14,9,11,6,10)
    p(IVORY,7,7,10,3,17,3,20,6,18,9,8,9)
    p(INK,9,8,14,9,12,12,9,11)
    p(INK,17,9,20,8,19,11,17,11)
    g.dot(12,10,RUBY);g.dot(18,10,RUBY)
    l(INK,14,13,15,12)
    if elite:
        p(SLATE,4,2,10,5,15,1,19,5,23,2,21,8,6,8)
        l(GILT,5,4,10,7,15,3,20,7,22,4)
        p("#662345",12,15,21,13,22,24,17,29,10,23)
        l(BRASS,10,16,20,13,22,24,17,29,10,23,10,16)
        g.eye(16,20,4,RUBY)
        l(BRASS,25,6,23,29,w=2)
        g.gem(26,6,3,5,STEEL[1],IVORY)
    else:
        l(IVORY,19,15,21,19,24,17,w=2)
        p(STEEL[2],23,16,25,8,28,5,27,13,24,17)
        l(IVORY,24,15,28,6)
        l(BRASS,21,16,26,18)
        g.gem(7,17,4,5,SLATE,BRASS)
        g.gem(7,17,2,3,COAL)
    return g.finish()


def hound(frame, elite):
    g=Glass((48,32) if elite else (36,24),(36,24))
    p,l=g.p,g.l
    dy=(0,-1,0,1)[frame]
    for x,s in ((10,-1),(23,1)):
        for k in (-1,1):
            step=(5,1,-4,0)[frame]*s*k
            y=21-max(0,(0,3,0,-3)[frame]*k)
            l(WINE[0] if k<0 else WINE[2],x,13+dy,x-s*2,17+dy,x+step,y,x+step+2,y,w=2)
    p(WINE[1],2,4+dy,9,10+dy,18,6+dy,25,9+dy,26,15+dy,15,14+dy,7,16+dy,6,10+dy)
    p(WINE[2],2,4+dy,9,10+dy,5,9+dy)
    p(WINE[2],7,11+dy,12,7+dy,16,7+dy,12,10+dy)
    p(WINE[0],11,12+dy,19,9+dy,25,12+dy,19,15+dy)
    p(WINE[2],14,5+dy,23,7+dy,23,10+dy,17,12+dy,19,9+dy)
    p(WINE[1],21,2+dy,27,7+dy,30,4+dy,30,9+dy,34,12+dy,32,15+dy,25,15+dy,21,11+dy)
    p(INK,22,7+dy,29,10+dy,34,11+dy,32,14+dy,26,13+dy)
    l("#fff875",25,9+dy,28,10+dy,w=2)
    l(IVORY,28,13+dy,29,15+dy,30,13+dy)
    if elite:
        g.eye(14,10,6,EMBER[1])
        p(EMBER[2],4,2,13,6,9,6,14,11,6,7,9,7)
        p(IVORY,25,7,20,1,23,6,19,5)
        l(GILT,20,9+dy,23,16+dy,w=2)
    return g.finish()


def cultist(elite):
    g=Glass((36,40) if elite else 32)
    p,l=g.p,g.l
    if elite:
        g.rosette(13,10,10,PRISM[0],PRISM[2],GILT,8)
    p(PRISM[0],12,3,18,9,16,14,24,23,18,21,14,29,9,26,3,28,7,18,4,14)
    p(PRISM[1],12,4,16,7,9,12,8,16,4,14)
    p(PRISM[2],12,4,9,10,5,13)
    p(PRISM[1],8,15,14,18,9,26,4,27)
    p(PRISM[2],8,15,10,17,5,24)
    p(PRISM[1],14,18,17,15,22,21,17,20,14,26)
    p(INK,9,11,15,8,18,11,15,15,10,14)
    l(TEAL,12,12,16,11)
    l(BRASS,7,13,13,17,18,13)
    l(GILT,13,17,12,23)
    l(BRASS,21,28,25,9,w=2)
    g.gem(25,8,4,6,PRISM[2],GILT)
    g.gem(25,8,3,4,"#208595",TEAL)
    l(IVORY,18,17,23,18,w=2)
    if elite:
        g.eye(13,19,4,TEAL,PRISM[2])
        g.spark(24,6,3,PEARL)
        g.gem(8,28,1,2,TEAL)
    return g.finish()


def giant(elite):
    g=Glass(54 if elite else 36)
    p,l=g.p,g.l
    hi=EMBER if elite else TIDE
    for s in (0,1):
        x=7+10*s
        p(SLATE,x,19,x+6,16,x+7,28,x,29)
        l(hi[1],x,25,x+5,23)
    if elite:
        g.pair(EMBER[1],3,2,9,10,10,2,16,13,5,17)
    p(STEEL[0],6,8,14,4,24,8,23,19,16,25,8,20)
    g.pair(hi[0],1,13,5,7,10,10,7,21,3,25,1,22)
    g.pair(hi[1],1,13,5,6,10,8,9,13,4,16)
    g.pair(hi[2],1,13,5,6,10,8,5,10)
    g.pair(hi[2],2,19,7,16,4,19,3,22)
    g.pair(hi[0],9,9,15,13,14,21,8,17)
    g.pair(hi[2],7,10,14,13,13,15)
    g.gem(16,17,5,7,hi[1],hi[2])
    g.gem(16,17,3,4,hi[3])
    p(COAL,11,5,17,3,21,6,19,10,14,11,11,9)
    p(hi[1],11,5,17,3,21,6,16,6)
    l(hi[3],14,8,19,7)
    if elite:
        g.eye(16,17,5,INK,hi[2])
        g.pair(BRASS,1,22,9,19,7,22,4,24)
    return g.finish()


def comet(elite):
    g=Glass(36 if elite else 32)
    p,l=g.p,g.l
    g.pair(WINE[2],8,21,14,24,6,29,4,28)
    p(EMBER[1],12,15,12,9,7,8,4,3,11,6,14,5,19,11,19,14)
    p(EMBER[2],14,11,10,7,16,8,16,5,19,10)
    if elite:
        g.rosette(15,17,14,EMBER[0],EMBER[1],GILT,10)
    g.disc(16,18,10,EMBER[0])
    g.disc(15,17,9,EMBER[1])
    p(EMBER[2],6,18,9,12,17,8,13,14,10,21)
    l(PEARL,9,15,12,12,15,11)
    g.eye(17,18,8,INK,PEARL)
    g.gem(16,24,2,2,GILT)
    g.spark(5,4,3,GILT)
    if elite:
        g.pair(GILT,5,10,12,14,10,15,6,14)
        g.pair(IVORY,10,25,14,26,8,29)
    return g.finish()


def wraith(elite):
    g=Glass(40 if elite else 32)
    p,l=g.p,g.l
    g.pair(PRISM[0],3,5,10,9,15,15,8,20,1,24,4,17,5,12)
    g.pair(PRISM[1],2,6,10,9,10,13,6,10,7,16)
    p(PRISM[1],14,15,22,18,8,29,11,23,4,25)
    p(PRISM[2],15,18,16,20,6,24)
    p(COAL,9,3,15,7,21,3,22,11,18,17,24,19,15,21,9,12)
    p(PRISM[2],9,3,14,8,10,8)
    p(PRISM[2],21,3,20,9,17,8)
    g.pair(RUBY,10,10,15,12,13,13)
    g.gem(16,16,2,3,PRISM[2])
    g.pair(PRISM[3],2,22,6,17,6,20,4,21)
    if elite:
        g.pair(PRISM[2],1,2,7,5,9,9,3,6)
        g.eye(16,6,4,RUBY,TEAL)
        p(PRISM[2],21,21,28,17,20,25,16,26)
    return g.finish()


def seraph(elite):
    g=Glass((48,54) if elite else 32)
    p=g.p
    if elite:
        g.rosette(16,14,14,EMBER[0],EMBER[1],GILT)
        for y in (3,10,17):
            g.pair(GILT,1,y,11,y+5,14,16,5,y+7)
            g.pair(EMBER[1],1,y,11,y+7,6,y+6)
            g.pair(PEARL,2,y+1,10,y+5,5,y+4)
        g.gem(16,20,6,10,EMBER[1],GILT)
        g.gem(16,20,3,8,PEARL,EMBER[2])
    else:
        p(EMBER[1],3,17,6,8,9,14,14,9,16,2,23,9,22,15,27,10,28,18,24,25,18,28,10,26)
        p(EMBER[2],6,19,11,15,19,6,19,13,24,18,26,15,22,23,14,27,9,24)
        p(PEARL,10,20,16,13,21,18,20,22,14,24)
        g.spark(8,5,2,EMBER[2])
    g.eye(16,14 if elite else 18,7,INK,PEARL)
    return g.finish()


def reaper(elite):
    g=Glass(72 if elite else 64,64)
    p,l=g.p,g.l
    c=PRISM if elite else TIDE
    g.rosette(30,24,20,SLATE,c[0],BRASS,12)
    if elite:
        g.pair(c[2],1,6,18,20,19,26,4,17,axis=30)
        g.pair(c[1],3,21,17,24,15,31,axis=30)
    p(COAL,23,12,33,11,42,22,40,32,54,54,36,47,29,61,24,52,6,59,16,39,10,37)
    p(c[0],22,25,36,31,25,53,21,46,8,58,18,38)
    p(c[1],21,31,26,34,10,55,18,37)
    p(c[2],17,36,21,35,10,48)
    p(c[1],34,33,38,27,50,51,38,42,29,58)
    p(c[1],12,30,24,13,33,11,42,23,32,18,18,31)
    p(INK,18,26,31,16,41,22,34,31,28,33)
    g.eye(30,24,8,IVORY,c[2])
    l(BRASS,15,28,30,37,44,28,w=2)
    g.gem(30,37,3,6,c[2],IVORY)
    # Crescent, broad silhouette and countercut.
    l(BRASS,37,61,50,8,w=3)
    p(c[2],58,22,50,13,33,8,16,8,4,15,14,5,33,2,51,5,57,10)
    p(IVORY,4,15,14,5,33,2,51,5,33,5,16,7)
    p(c[1],24,8,46,6,55,13,47,10)
    g.gem(45,32,4,5,BONE,IVORY)
    if elite:
        g.eye(30,39,6,INK,GILT)
        g.gem(51,9,3,4,RUBY,IVORY)
    return g.finish()


def titan(inferno):
    g=Glass(128,96)
    p,l=g.p,g.l
    c=EMBER if inferno else PRISM
    ray=IVORY if inferno else TEAL
    g.rosette(48,31,29,c[0],c[1],GILT,20)
    # A theatre of cut-glass feathers, descending around the hollow sternum.
    for i in range(5):
        x,y = 3+2*i, 4+14*i
        g.pair(COAL,x,y, x+14,y+12, 31,34+i*4, 39,43+i*4,
               27,57+i*4, x+5,y+16, x,y+18,axis=47.5)
        g.pair(c[1],x,y, x+9,y+11, 29,34+i*5, x+8,y+16,axis=47.5)
        g.pair(c[2],x,y, x+10,y+13, x+7,y+12,axis=47.5)
        g.pair(c[0],x+1,y+13, x+8,y+19, 28,43+i*4, x+6,y+23,axis=47.5)
        g.pair(BRASS,x+5,y+14, x+9,y+16, x+6,y+18,axis=47.5)
    g.pair(c[1],24,36,34,31,47,42,42,58,29,62,20,79,22,52,axis=48)
    g.pair(c[2],25,36,36,33,27,40,22,57,axis=48)
    g.pair(COAL,28,41,44,49,44,63,31,74,34,87,24,79,axis=48)
    g.pair(c[0],33,53,44,61,36,83,axis=48)
    g.pair(GILT,28,40,43,48,39,50,axis=48)
    g.pair(c[2],24,59,30,55,24,76,axis=48)
    g.gem(48,64,16,29,c[0],c[1])
    g.gem(48,60,11,25,COAL)
    g.gem(48,77,4,10,c[2],ray)
    # Director's mask or high horned furnace.
    p(COAL,32,21,48,11,64,21,59,36,48,46,37,36)
    g.pair(BRASS,32,25,21,10,26,8,34,17,40,20,45,30,axis=48)
    g.pair(GILT,24,8,26,18,34,24,30,22,axis=48)
    g.pair(c[1],33,24,46,34,45,40,36,34,axis=48)
    g.pair(c[2],34,26,45,32,38,32,axis=48)
    if inferno:
        g.pair(EMBER[2],30,4,39,19,42,7,48,17,48,24,36,22,axis=48)
        g.pair(ray,34,24,47,28,42,30,axis=48)
        g.pair(ray,44,34,47,40,42,37,axis=48)
        g.disc(48,56,12,GILT);g.disc(48,56,10,EMBER[1]);g.spark(48,55,9,PEARL)
    else:
        g.eye(48,25,15,PRISM[2],TEAL)
        g.gem(48,9,4,8,GILT,PEARL)
        g.rosette(48,56,16,PRISM[1],PRISM[2],ray,10)
        g.disc(48,56,7,INK);g.eye(48,56,6,c[2],IVORY)
    for x,y in ((14,46),(81,46),(20,86),(75,86),(9,28),(86,28)):
        g.spark(x,y,2,ray)
    return g.finish(2)


def floor(kind):
    g = Glass(64,64)
    p,l = g.p,g.l
    # Preserve the asset contract (including historic filenames), not the
    # old motifs. Staggered smoked walnut: no seams at tile boundaries.
    rng = random.Random(913 + sum(map(ord, kind)))
    under = "#251821"
    g.d.rectangle((0,0,63,63),fill=under)
    if kind == "wall":
        for x in range(0,64,16):
            g.d.rectangle((x+1,1,x+14,62),fill="#3d202b")
            g.d.rectangle((x+2,4,x+5,57),fill="#602738")
            g.d.rectangle((x+6,4,x+8,57),fill="#763234")
            g.d.rectangle((x+11,2,x+14,62),fill="#231624")
        for y in (2,6,56,61):
            l("#ae7144" if y in (2,61) else "#744236",0,y,63,y)
    else:
        # The grain follows the boards, not a fixed square grid.
        wood = ("#412729","#462a2b","#40262a","#482a29","#432829")
        grain = ("#51302c","#392329","#50302b","#492c28")
        for row in range(8):
            y = row * 8
            # Long boards with a single occasional joint instead of a brick bond.
            g.d.rectangle((0,y,63,y+7),fill=rng.choice(wood))
            l("#341e24",0,y,63,y)
            l("#50302c",0,y+1,63,y+1)
            for k in range(5):
                xx, yy = rng.randrange(58), y+rng.randrange(2,8)
                l(rng.choice(grain),xx,yy,min(63,xx+rng.randrange(6,24)),yy)
            if rng.randrange(3):
                x = rng.randrange(7,57)
                l("#322128",x,y+1,x,y+7)
                l("#58362d",x+2,y+2,x+2,y+2)
    return g.finish(0)


def shrine(kind):
    size={"altar":(84,108),"wall":50}.get(kind,256)
    g=Glass(size,64)
    p,l=g.p,g.l
    if kind=="wall":
        p(COAL,2,9,31,1,61,9,61,55,32,62,2,55)
        for y in (10,26,42):
            p(SLATE,4,y,31,y+5,59,y,59,y+12,31,y+17,4,y+12)
            l(STEEL[1],5,y,31,y+5,58,y,w=2)
        g.gem(32,31,15,22,BRASS,GILT)
        g.gem(32,31,12,19,COAL,SLATE)
        g.eye(32,30,9,INK,RUBY)
        return g.finish()
    # Both states share the carved gold / amethyst instrument casing.
    # Only the central jewel changes; its single floor ring is drawn at runtime.
    active = kind == "obelisk_active"
    bronze, gold, silk = "#885039", "#dc9956", "#ffdf91"
    core = "#fff5c9" if active else "#9069a5"
    body, edge = "#271d35", "#46324c"
    for y,w in ((52,28),(49,24),(45,19)):
        p(INK,32-w,y,32,y-6,32+w,y,32+w,y+4,32,y+9,32-w,y+4)
        p(edge,32-w,y,32,y-6,32+w,y,32,y+5)
        p(body,32-w,y,32,y+5,32+w,y,32+w,y+3,32,y+8,32-w,y+3)
        l(gold,32-w,y+1,32,y+6,32+w,y+1,w=.45)
    if kind=="altar":
        # The round aperture receives the live summon portrait.
        g.pair(body,7,42,7,20,15,10,22,28,22,44,axis=32)
        g.pair(gold,8,20,14,12,12,36,10,39,axis=32)
        g.pair(silk,8,20,14,12,12,20,axis=32)
        p(INK,15,25,49,25,44,47,32,52,20,47)
        p("#574044",18,28,46,28,41,45,32,48,23,45)
        g.disc(32,18,14,bronze)
        g.disc(32,18,12,gold)
        g.disc(32,18,11,INK)
        l(gold,18,30,32,34,46,30,w=1.4)
        for x in range(24,42,4):
            l(INK,x,35,x,42,w=2.3)
            l(gold,x,36,x,40,w=.6)
        g.gem(32,46,4,4,bronze,silk)
    else:
        # Brass fluting fans out from the plinth like an Art Deco pipe organ.
        for i in range(3):
            x=7+i*4
            y=22-i*5
            g.pair(INK,x-2,y+1,x+3,y-5,x+4,39,x,43,axis=32)
            g.pair(bronze,x-1,y+1,x+2,y-3,x+2,38,x,40,axis=32)
            g.pair(gold,x-1,y+1,x+2,y-3,x+1,y+7,x,34,axis=32)
            g.pair(silk,x-1,y+1,x+2,y-3,x+1,y+1,axis=32)
        g.gem(32,26,16,25,INK)
        g.gem(32,26,15,24,bronze,gold)
        g.gem(32,26,14,22,body,PRISM[0])
        g.gem(32,26,12,20,PRISM[0],PRISM[1])
        g.gem(32,26,8,18,"#593674","#9f72cb")
        g.gem(32,26,5,15,"#422760","#633c94")
        l(silk,19,25,32,3,36,10,w=.45)
        l(gold,20,30,32,48,44,30,w=.6)
        g.disc(32,25,8,INK)
        g.disc(32,25,7,gold)
        g.disc(32,25,6,body)
        g.gem(32,25,5,5,"#ffe481" if active else "#4a315b",core)
        if active:
            g.spark(32,25,3,PEARL)
        g.gem(32,54,2,3,bronze,gold)
    return g.finish(2)


def treasure(name):
    g=Glass({"soul_ethereal":64,"soul_ethereal_sm":24}.get(name,32))
    p,l=g.p,g.l
    if name=="item_chest":
        p(BRASS,3,11,8,6,23,6,28,11,28,25,3,25)
        p(WINE[1],5,12,8,8,23,8,26,12,26,23,5,23)
        l(GILT,5,14,26,14,w=2)
        for x in (7,23):
            l(GILT,x,10,x,23,w=2)
        g.eye(15,15,6,INK,GILT)
    else:
        if name!="crystal_soul":
            p(TIDE[1],4,19,7,9,11,13,16,2,22,15,27,8,27,19,17,30)
            p(TEAL,9,16,15,7,16,16,22,11,22,22,16,28)
        g.gem(16,16,10,13,"#448af2",TIDE[2])
        p("#1c477c",6,16,16,18,26,16,16,29)
        g.gem(16,16,6,10,TEAL,PEARL)
        g.gem(16,16,2,5,"#3c98e0")
    return g.finish()


def effect(name):
    g=Glass()
    p,l=g.p,g.l
    if name=="fire":
        p(EMBER[1],2,6,16,9,12,4,25,8,30,15,25,23,15,26,1,23,14,19,6,16,13,15)
        p(EMBER[2],12,10,25,10,29,16,22,23,9,21,19,17)
        g.spark(22,16,6,PEARL)
    elif name in ("scythe","wind"):
        c=PRISM if name=="scythe" else TIDE
        p(c[1],27,2,22,6,15,13,14,20,24,29,13,27,5,20,6,11,13,5)
        p(c[2],25,3,13,7,9,15,11,21,22,29,11,25,5,18,7,10,13,5)
        l(PEARL,22,4,12,6,6,13,6,18,w=2)
        if name=="scythe":
            l(GILT,5,25,24,7,w=2)
    elif name=="lightning":
        p("#327daf",1,21,13,10,14,15,24,9,24,13,30,10,20,22,19,17,9,23,10,18)
        l(PEARL,2,21,12,14,12,19,22,13,22,17,29,11,w=2)
    elif name in ("poison","magic","holy"):
        c={"poison":("#134436","#27a348","#92ee57","#ecffb5"),"magic":PRISM,"holy":EMBER}[name]
        g.rosette(16,16,14,c[0],c[2],c[3],8)
        g.disc(16,16,7,c[1]); g.spark(16,16,6,c[3])
    elif name=="axe":
        l(BRASS,7,27,24,5,w=3)
        p(STEEL[1],4,17,6,7,16,4,19,11,26,12,27,22,21,28,16,17)
        l(IVORY,4,17,6,7,16,4,w=2);l(IVORY,27,14,26,22,21,28,w=2)
        g.gem(16,14,4,4,GILT,PEARL)
    else:
        c=TIDE if name=="ice" else WINE if name=="dagger" else STEEL
        l(BRASS,3,16,16,16,w=3)
        p(c[1],8,16,16,10,30,16,16,22)
        p(c[2],9,15,16,10,30,16)
        l(PEARL,10,16,28,16)
        if name=="arrow":
            p(GILT,2,10,9,15,9,17,2,22,5,16)
        elif name=="dagger":
            l(GILT,10,10,10,22,w=2)
    return g.finish()


SPRITES = {
    "mob_skeleton_white.png": lambda: skeleton(False),
    "mob_hound_0.png": lambda: hound(0,False),
    "mob_hound_1.png": lambda: hound(1,False),
    "mob_hound_2.png": lambda: hound(2,False),
    "mob_hound_3.png": lambda: hound(3,False),
    "mob_cultist.png": lambda: cultist(False),
    "mob_golem.png": lambda: giant(False),
    "mob_kamikaze.png": lambda: comet(False),
    "mob_shadow_demon.png": lambda: wraith(False),
    "mob_fire_elemental.png": lambda: seraph(False),
    "mob_bringer_death.png": lambda: reaper(False),
    "mob_tier09_dread_phalanx.png": lambda: skeleton(True),
    "mob_tier10_hellhound.png": lambda: hound(0,True),
    "mob_tier11_void_cultist.png": lambda: cultist(True),
    "mob_tier12_obsidian_colossus.png": lambda: giant(True),
    "mob_tier13_nuke_bomber.png": lambda: comet(True),
    "mob_tier14_shadow_stalker.png": lambda: wraith(True),
    "mob_tier15_solar_archon.png": lambda: seraph(True),
    "mob_tier16_avatar_oblivion.png": lambda: reaper(True),
    "mob_tier17_void_lord.png": lambda: titan(False),
    "mob_tier18_inferno_archdemon.png": lambda: titan(True),
    "knight_idle_0.png": lambda: knight(0,False),
    "knight_idle_1.png": lambda: knight(1,False),
    "knight_idle_2.png": lambda: knight(2,False),
    "knight_idle_3.png": lambda: knight(3,False),
    "knight_walk_0.png": lambda: knight(0,True),
    "knight_walk_1.png": lambda: knight(1,True),
    "knight_walk_2.png": lambda: knight(2,True),
    "knight_walk_3.png": lambda: knight(3,True),
}
STRUCTURES = {"structure_altar.png", "structure_wall.png", "structure_obelisk.png", "structure_obelisk_active.png"}
DROPS = {"crystal_soul.png", "soul_ethereal.png", "soul_ethereal_sm.png", "item_chest.png"}
SHOTS = {"proj_wind.png", "proj_fire.png", "proj_magic.png", "proj_holy.png", "proj_ice.png",
         "proj_poison.png", "proj_axe.png", "proj_arrow.png", "proj_lightning.png", "proj_dagger.png", "proj_scythe.png"}
TILES = {"floor_dungeon_plain.png", "floor_dungeon_cracked.png", "floor_dungeon_runic.png",
         "floor_dungeon_blood.png", "floor_stone.png", "wall_brick.png"}


def main():
    args = parse_generation_args(argparse.ArgumentParser(description=__doc__), "eclipse")
    sprites = args.out_root/"assets"/"sprites"
    tiles = args.out_root/"assets"/"tiles"
    sprites.mkdir(parents=True)
    tiles.mkdir(parents=True)
    for name, make in SPRITES.items():
        make().save(sprites/name)
    for name in sorted(STRUCTURES):
        shrine(Path(name).stem.removeprefix("structure_")).save(sprites/name)
    for name in sorted(DROPS):
        treasure(Path(name).stem).save(sprites/name)
    for name in sorted(SHOTS):
        effect(Path(name).stem.removeprefix("proj_")).save(sprites/name)
    for name in sorted(TILES):
        floor(Path(name).stem.removeprefix("floor_dungeon_").split("_")[0]).save(tiles/name)
    print(args.out_root)


if __name__ == "__main__":
    main()
