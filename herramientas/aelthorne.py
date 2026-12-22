# Dibuja Aelthorne (isla-catedral) en pixel art, 384x216, con la escala obsidiana/plata del brief.
import random, sys
from PIL import Image, ImageDraw
random.seed(1794)
W,H=384,216; im=Image.new('RGB',(W,H)); d=ImageDraw.Draw(im)
cielo=['#09090b','#0d0d10','#111114','#18181b','#222228','#2e2e35','#3e3e46']
cortes=[0,34,62,86,106,124,140,158]
for i,c in enumerate(cielo):
    d.rectangle([0,cortes[i],W,cortes[i+1]],fill=c)
    if i:  # borde tramado de dos filas
        for y,p in ((cortes[i]-1,2),(cortes[i]-2,4)):
            for x in range(y%2,W,p): im.putpixel((x,y),tuple(int(c[k:k+2],16) for k in(1,3,5)))
for _ in range(70):
    x,y=random.randrange(W),random.randrange(80); d.point((x,y),fill=random.choice(['#52525b','#a1a1aa','#e4e4e7']))
# luna
cx,cy=262,62
for r,c in ((46,'#1c1c21'),(41,'#2e2e35'),(36,'#e4e4e7')):
    d.ellipse([cx-r,cy-r,cx+r,cy+r],fill=c)
for x,y,r in ((250,50,7),(276,72,9),(256,80,4),(278,44,4),(240,66,3)): d.ellipse([x-r,y-r,x+r,y+r],fill='#c6c6cc')
# nubes en franjas
for x,y,l in ((196,74,70),(214,77,96),(286,52,60),(300,55,70),(20,96,90),(44,99,70),(110,58,40)):
    d.rectangle([x,y,x+l,y+1],fill='#222228')
H0=158
# costa lejana
x=0
while x<W:
    h=random.randint(2,7); w=random.randint(6,16); d.rectangle([x,H0-h,x+w,H0],fill='#2a2a31'); x+=w
# isla
osc='#09090b'; med='#111114'; luz='#2e2e35'; vent='#f4f4f5'
base=[(176,H0),(186,150),(196,146),(204,136),(218,130),(228,120),(240,114),(286,114),(298,122),(308,130),(322,136),(332,146),(346,151),(358,H0)]
d.polygon(base,fill=osc)
def casa(x,y,w,h,c,tj=True):
    d.rectangle([x,y-h,x+w,y+8],fill=c)
    if tj:
        for k in range(w//2+2): d.line([x-1+k,y-h-k,x+w+1-k,y-h-k],fill=c)
    d.line([x,y-h,x,y+4],fill=luz)
def ven(x,y): d.rectangle([x,y,x,y+1],fill=vent)
for x,y,w,h,c in ((190,150,7,7,med),(201,146,8,9,osc),(212,138,8,10,med),(224,130,8,11,osc),(300,130,8,11,med),(311,138,9,9,osc),(323,146,8,9,med),(336,151,7,6,osc),(207,152,9,8,med),(222,146,9,10,osc),(238,150,10,14,med),(254,152,9,13,osc),(270,151,10,14,med),(287,149,9,12,osc),(303,151,9,9,med)):
    casa(x,y,w,h,c)
    for _ in range(2):
        if random.random()<.75: ven(x+random.randint(2,w-2),y-random.randint(1,max(2,h-3)))
# muralla
d.rectangle([180,153,352,H0],fill=med)
for x in range(180,352,4): d.rectangle([x,151,x+1,153],fill=med)
for x in (196,234,272,310,340): d.rectangle([x,146,x+6,H0],fill=osc); d.line([x,146,x,H0],fill=luz)
# catedral
d.rectangle([236,92,290,122],fill=osc)
for k in range(8): d.line([236+k,92-k,290-k,92-k],fill=osc)
for x in (240,248,256,264,272,280): d.rectangle([x,100,x+1,108],fill='#a1a1aa' if x in(256,264) else vent)
for x in range(236,292,9): d.line([x,96,x,120],fill=luz)
for x,t in ((232,70),(286,74)):
    d.rectangle([x,t,x+8,122],fill=osc); d.line([x,t,x,120],fill=luz)
    for k in range(5): d.rectangle([x+k,t-k*4-4,x+8-k,t-k*4],fill=osc)
    d.rectangle([x+4,t+7,x+4,t+12],fill=vent)
d.rectangle([255,64,269,92],fill=osc); d.line([255,64,255,90],fill=luz)
for k in range(8): d.rectangle([255+k,64-(k+1)*5,269-k,64-k*5],fill=osc)
d.line([262,14,262,26],fill=osc); d.line([259,18,265,18],fill=osc)
d.rectangle([260,72,264,79],fill='#a1a1aa'); d.point((262,75),fill=vent)
# mar
for i,c in enumerate(['#222228','#18181b','#111114','#09090b']): d.rectangle([0,H0+1+i*13,W,H],fill=c)
for y in range(H0+2,H,3):
    a=(y-H0)
    for _ in range(9):
        x=cx+random.randint(-14-a//2,14+a//2); l=random.randint(2,9)
        d.line([x,y,x+l,y],fill=random.choice(['#52525b','#a1a1aa','#3a3a42']))
    for _ in range(5):
        x=random.randrange(W); d.line([x,y,x+random.randint(3,14),y],fill='#34343b' if a<26 else '#1e1e23')
# barco
d.rectangle([92,163,112,166],fill=osc); d.line([102,146,102,163],fill=osc); d.polygon([(103,148),(103,160),(113,160)],fill='#52525b'); d.point((94,161),fill=vent)
# pajaros
for x,y in ((206,60),(213,54),(222,64),(312,88),(320,83)): d.point([(x-2,y-1),(x-1,y),(x,y+1),(x+1,y),(x+2,y-1)],fill=osc)
im=im.quantize(48); im.save(sys.argv[1],optimize=True)
im.convert('RGB').resize((W*4,H*4),0).save(sys.argv[2])
