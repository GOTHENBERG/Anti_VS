// Anti_VS · Les loges. Procedural vector source. No input sprite is edited.
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;

using System.IO;


using B=System.Drawing.Bitmap;
class Lodges {
 const int K=25,M=113,W=227;
 static int plane=0,mask=0,mode=0;
 static B bmp; static Graphics g;
 static string file(int i){return "T"+i.ToString("00");}
 static Color grey(int a){return Color.FromArgb(255,a,a,a);}
 static Color ink(int l){return grey(mode==0?l:mode==1?0:mode==2?plane:mask==mode?255:0);}
 static Point[] points(int[] xy){Point[] pts=new Point[xy.Length/2]; for(int i=0;i<pts.Length;i++)pts[i]=new Point(xy[i*2],xy[i*2+1]);return pts;}
 static void P(int l,params int[] xy){using(var br=new SolidBrush(ink(l)))g.FillPolygon(br,points(xy));}
 static void E(int l,int x,int y,int w,int h){using(var br=new SolidBrush(ink(l)))g.FillEllipse(br,x,y,w,h);}
 static void R(int l,int x,int y,int w,int h){using(var br=new SolidBrush(ink(l)))g.FillRectangle(br,x,y,w,h);}
 static void L(int l,int w,params int[] xy){using(var pen=new Pen(ink(l),w)){pen.LineJoin=LineJoin.Round;pen.StartCap=LineCap.Round;pen.EndCap=LineCap.Round;g.DrawLines(pen,points(xy));}}
 static void A(int l,int w,int x,int y,int a,int b,int start,int end){using(var pen=new Pen(ink(l),w)){pen.StartCap=LineCap.Round;pen.EndCap=LineCap.Round;g.DrawArc(pen,x,y,a,b,start,end);}}
 static void mirror(Action f){f(); var s=g.Save();g.TranslateTransform(84,0);g.ScaleTransform(-1,1);f();g.Restore(s);}
 static void Di(int l,int x,int y,int w,int h){P(l,x-w,y,x,y-h,x+w,y,x,y+h);}
 static void Bone(int x,int y,int x2,int y2){
     L(K,10,x,y,x2,y2);E(K,x-7,y-6,12,11);E(K,x-3,y-2,12,11);
     L(M,5,x,y,x2,y2);E(W,x-5,y-4,8,7);E(W,x,y,6,6);
     L(W,2,x,y,x2,y2);
 }
 static void Skull(){
    plane=49;mirror(delegate{Bone(8,17,45,56);});
    plane=82;
    P(K,10,79,8,58,16,43,28,32,56,32,68,43,76,58,74,79,61,87,23,87);
    mirror(delegate{
      P(M,11,62,16,46,27,35,39,34,34,43,22,50);
      P(W,13,58,17,45,28,37,24,44);
      P(M,10,64,18,55,26,53,25,58,17,63,12,71);
      P(W,10,63,17,55,24,54,17,58);
      P(M,12,74,18,66,25,63,25,68,18,74,15,79);
    });
    plane=123;
    P(K,20,13,27,5,37,2,49,2,60,6,65,15,65,27,59,35,59,41,50,42,49,48,34,48,33,42,24,41,24,35,19,28);
    P(M,22,14,31,6,49,4,60,10,62,25,55,34,56,39,47,39,47,44,35,44,34,39,27,39,28,32,22,26);
    P(W,23,15,31,7,47,5,56,10,58,18,53,23,32,24,30,33,25,27);
    P(W,28,34,38,31,48,32,53,35,43,40,32,38);
    mirror(delegate{
      P(K,26,21,30,19,39,23,38,29,32,32,27,29);
      R(K,37,39,3,6);
    });
    P(K,38,35,42,29,46,35);R(W,35,38,3,5);R(W,40,38,4,6);R(W,46,38,3,5);
 }
 static void Hound(){
    plane=74;
    P(K,3,64,5,29,23,38,35,33,49,33,61,38,79,29,81,64,74,86,10,86);
    mirror(delegate{
      P(M,6,59,7,33,27,44,24,53,14,55,12,71);
      P(W,7,34,25,44,19,46,9,39);
      P(K,11,42,18,47,12,53);
      P(M,5,62,14,55,24,56,19,72,9,79);
      P(W,6,62,13,57,20,57,11,63);
      P(K,8,65,21,59,11,70);
    });
    plane=109;
    P(K,8,52,30,35,42,30,54,35,76,52,73,61,42,55,11,61);
    P(M,10,52,32,37,42,33,52,37,74,52,69,57,42,50,15,57);
    P(W,11,52,32,37,42,33,46,35,27,44,17,53);
    P(K,22,48,36,43,42,45,48,43,62,48,58,51,42,50,26,51);
    plane=137;P(K,33,42,42,40,51,42,51,50,42,57,33,50);
    P(W,36,44,42,43,48,44,48,49,42,54,36,49);
    P(K,39,46,45,46,42,50);
    plane=167; P(K,32,40,42,39,52,40,51,49,42,54,33,49);P(M,34,42,42,41,50,42,48,48,42,50,36,48);P(K,37,43,47,43,42,48);P(W,35,41,45,41,44,43,36,43);
 }
 static void Magus(){
    plane=32;
    P(K,56,76,68,33,74,33,64,85,56,87);
    L(M,3,71,33,61,82);L(W,2,69,35,63,61);
    P(K,59,19,75,4,83,24,72,39,64,35);
    P(M,62,20,74,10,80,24,70,34);
    P(W,65,21,74,10,71,24,70,30);
    plane=60;
    P(K,19,91,20,42,15,38,24,19,38,8,56,2,46,16,52,34,58,44,53,49,56,87);
    P(M,23,42,21,31,33,13,53,4,40,17,36,34);
    P(W,26,28,34,14,50,6,35,18,29,32);
    plane=86;
    P(K,7,52,12,41,22,35,39,27,53,34,58,43,55,50,26,57);
    P(M,10,49,15,42,37,31,51,35,55,41,33,40);
    P(W,12,47,16,42,38,31,48,35,33,36);
    P(M,12,50,32,42,55,43,50,46,32,45);
    P(K,15,58,28,50,52,48,60,57,63,85,12,85);
    P(M,14,63,22,56,28,54,17,80,12,83);
    Di(W,40,25,3,5);
    plane=135; Di(K,44,41,8,11); Di(W,44,41,5,7); Di(K,44,41,2,3);
 }
 static void Bell(){
    P(K,30,56,31,43,26,29,26,18,29,10,36,6,48,6,55,10,58,18,58,29,53,43,54,56);
    P(M,32,35,29,26,30,16,36,12,50,12,55,17,54,30,49,44,49,55,36,55);
    P(W,31,27,35,36,38,47,35,48);
    P(K,37,38,45,36,53,30,49,41,42,47);
    E(W,28,7,28,22); E(K,31,10,22,16); E(M,36,16,13,8);
    P(K,37,24,40,16,42,20,46,14,47,22,44,26);
    P(K,26,18,26,3,37,9,47,9,58,3,58,18,53,29,44,34,38,34,31,29); P(M,29,16,29,8,36,13,48,13,55,8,55,16,51,23,45,30,39,30,33,23); P(K,31,15,42,20,53,15,48,25,42,28,36,25);P(W,32,15,40,19,39,21,34,20);P(W,52,15,44,19,45,21,50,20); P(M,36,26,42,22,48,26,45,31,39,31);P(K,38,25,46,25,42,29);
 }
 static void Cerberus(){
    plane=45;P(K,8,80,13,52,25,38,60,38,71,52,76,80,63,89,22,89);
    plane=79;
    mirror(delegate{var s=g.Save();g.TranslateTransform(23,61);g.RotateTransform(-14);g.ScaleTransform(.68f,.80f);g.TranslateTransform(-42,-56);Bell();g.Restore(s);});
    plane=114;Bell();
    plane=129;P(K,6,63,14,47,40,42,70,47,78,63,68,87,17,87);
    mirror(delegate{P(M,8,63,16,49,36,45,38,52,23,56,15,71);P(W,10,59,16,49,33,46,19,52);P(M,10,72,18,68,19,76,15,82);});
 }
 static void Stage(){
    plane=145;P(K,16,88,17,58,24,51,42,46,60,51,67,58,68,88);
    P(M,18,63,20,57,25,53,42,49,59,53,64,57,66,63,58,65,42,54,26,65);
    P(W,19,61,21,56,28,53,42,49,48,51,34,53,25,57);
    plane=26;mask=4;
    P(W,27,85,29,65,42,55,55,65,57,85);
    mask=0;
    plane=156;
    mirror(delegate{
        P(K,17,63,27,56,42,53,38,64,31,75,34,86,16,87);
        P(M,20,64,27,59,38,56,33,64,26,69,28,78,23,83);
        P(W,21,64,33,59,26,66);
        P(K,25,68,28,62,32,62);
        P(M,26,73,31,83,26,84,24,79);
        P(W,20,70,28,69,29,72,21,74);
    });
    plane=176;P(K,17,86,24,81,60,81,67,86,74,88,74,94,80,97,80,102,73,105,11,105,4,102,4,97,10,94,10,88);
    P(M,13,87,24,83,60,83,71,87,66,90,18,90);
    P(W,23,84,34,82,50,82,62,85,54,87,26,87);
    plane=202; P(M,13,92,72,92,72,94,13,94);
    plane=235;P(M,7,98,16,96,68,96,77,98,72,100,11,100);
    P(W,9,98,15,96,32,96,28,98);
    plane=245;Di(K,42,94,12,9); Di(W,42,94,9,6);
    plane=250;mask=3;Di(M,42,94,6,4);mask=0;
 }
 static void build(int n){
    if(n==1) Skull();else if(n==2) Hound();else if(n==3) Magus();else if(n==10) Cerberus();else Other(n);
    Stage();
 }
 static B sprite(int n,int pass){
    mode=pass;bmp=new B(84,108);g=Graphics.FromImage(bmp);g.SmoothingMode=SmoothingMode.None;g.PixelOffsetMode=PixelOffsetMode.Half;g.CompositingMode=CompositingMode.SourceCopy;
    build(n);g.Dispose(); return bmp;
 }
 static void Other(int n){
  switch(n){
   case 4: Frost(); break;case 5: Pop();break; case 6: Wings();break;case 7: Flame();break;
   case 8: Reaper();break; case 9: Shields();break;case 11: VoidPriest();break;
   case 12: Citadel();break;case 13: Chime();break;case 14: Ghost();break;
   case 15: Sun();break;case 16: Regent();break;
  }
 }
 static void Frost(){
   plane=50;mirror(delegate{
     P(K,9,75,1,38,10,25,16,32,18,16,27,11,37,47,42,89);
     P(M,11,70,4,40,10,31,17,43,21,65);
     P(W,10,33,16,43,8,41);P(K,10,45,15,58,16,47);
     P(M,18,35,20,18,25,15,34,46,27,52);
     P(W,19,30,21,18,24,17,24,36);
   });
   plane=82;P(K,19,86,25,51,27,21,42,1,56,17,60,47,65,86);
   P(M,29,27,42,7,53,18,56,36,48,47,37,50);
   P(W,30,26,42,7,39,33,34,43);P(W,42,7,53,18,45,16);
   P(K,44,17,54,24,48,37,44,41);
   plane=130;mirror(delegate{
     P(K,6,71,5,51,18,39,37,46,33,77,17,86);
     P(M,8,54,19,42,32,47,18,64,12,78);
     P(W,8,54,19,42,26,45,14,55);
     P(K,10,64,16,57,11,75);});
 }
 static void Pop(){
   plane=36;L(K,8,40,36,42,19,58,13,70,20);L(M,4,40,35,43,20,57,13,69,20);
   L(W,2,43,22,53,16);
   plane=61;P(K,55,16,66,16,72,6,75,16,83,15,78,24,81,32,71,29,65,35,63,24);
   P(W,62,19,69,19,72,14,73,20,79,19,74,23,76,28,71,25,67,29,67,23);
   plane=68;R(K,29,21,24,17);R(M,32,24,17,8);R(W,33,24,8,6);
   plane=90;E(K,6,28,70,64);
   E(M,9,31,61,59);E(K,20,34,49,54);
   P(W,12,49,19,39,30,34,25,39,17,47);
   R(K,19,82,45,5);
   plane=128;
   P(M,42,31,46,38,54,40,47,44,48,51,42,47,36,51,37,44,30,40,39,38);
   Di(W,42,42,4,6);
   P(M,71,49,72,64,65,74,66,61);
 }
 static void Wings(){
   plane=52;
   mirror(delegate{
     P(K,41,58,15,47,5,30,3,16,16,3,14,18,24,24,34,23);
     P(M,27,41,10,31,6,17,13,9,10,20,20,29);
     P(W,7,19,13,9,10,20,15,27);
   });
   plane=87;
   P(K,12,69,15,36,29,15,42,24,55,15,69,36,72,69,64,86,18,86);
   mirror(delegate{
     P(M,12,64,17,36,29,19,42,30,30,27,25,40,29,57,18,70);
     P(W,16,45,20,34,29,19,29,24,24,32);
     P(K,22,33,44,39,38,51,24,45);
     P(W,23,34,38,39,37,43,30,42);
   });
   plane=120;P(K,16,77,2,69,14,65,3,51,16,52,24,45,42,48,60,45,68,52,81,51,70,65,82,69,68,77,63,84,21,84);
   mirror(delegate{P(M,8,54,21,57,17,63); P(M,13,69,24,65,19,76);});
 }
 static void Flame(){
   plane=61;
   P(K,16,79,4,58,6,35,17,45,18,32,33,20,37,2,53,16,53,31,67,20,67,44,78,37,76,63,63,83,47,87,25,85);
   P(M,13,64,8,43,21,52,22,35,36,21,39,9,49,19,47,42,63,28,61,50,74,45,71,62,56,69,39,69);
   P(W,24,57,26,38,39,23,38,15,45,22,42,34,39,40,54,36,50,48,46,56,38,55);
   P(K,29,54,32,45,39,37,38,50,47,46,47,58);
   plane=94;
   P(K,4,69,21,47,44,48,64,46,80,65,74,71,66,85,17,85,10,74);
   mirror(delegate{P(M,7,66,18,52,28,51,17,66,18,76);P(W,7,66,18,52,22,53,12,65);});
 }
 static void Reaper(){
   plane=42;
   L(K,10,68,78,63,10);L(M,5,68,78,63,10);L(W,2,63,37,65,74);
   P(K,75,10,72,25,55,20,38,22,19,31,2,52,5,31,15,16,31,8,50,5,62,8,68,5);
   P(M,72,12,70,22,55,17,31,19,16,28,7,39,10,28,18,17,35,10,50,9);
   P(W,65,18,55,16,34,18,16,28,7,39,17,24,30,16,51,13);
   R(K,59,9,8,14);R(M,61,10,4,12);
   plane=110;
   P(K,10,70,21,49,37,29,48,27,55,41,60,62,72,80,58,86,19,86);
   P(M,13,72,24,50,37,33,47,30,36,41,29,57);P(W,22,55,37,33,47,30,34,43);
   P(M,41,35,47,33,54,49,52,62,47,44);
   P(W,35,43,40,42,47,43,44,47,38,47);
   plane=134;P(M,67,66,70,60,75,74,70,82);
 }
 static void Shields(){
   plane=40;
   mirror(delegate{
     L(K,6,12,69,12,26);
     L(M,2,12,70,12,25);P(K,5,29,12,8,20,29,12,34);P(M,8,28,12,15,16,28,12,31);
     P(W,8,28,12,15,11,29);
     R(K,9,25,6,4);R(M,10,25,4,2);
   });
   plane=60;
   P(K,15,80,17,44,27,37,29,27,55,27,57,37,68,44,70,80);
   plane=85;
   mirror(delegate{
     P(K,2,40,16,35,30,40,30,76,16,85,2,76);
     P(M,5,42,16,39,26,43,26,73,16,81,5,74);
     P(K,9,46,16,43,23,46,21,72,16,77,9,71);P(W,5,42,16,39,26,43,15,42,8,45,7,66);
     Di(M,15,57,6,9);
   });
   plane=121;
   P(K,22,22,42,15,62,22,61,48,42,62,23,48);
   P(M,25,24,42,18,59,24,58,47,42,57,26,47);
   P(K,30,27,42,23,54,27,53,44,42,51,31,44);
   P(W,25,24,42,18,59,24,43,21,28,26,26,44);
   Di(M,42,35,9,11);Di(K,42,35,5,7);Di(W,42,35,3,4);
 }
 static void VoidPriest(){
   plane=41;
   E(K,14,3,56,52); E(M,17,6,50,46);
   E(K,21,10,42,38);E(M,25,14,34,30); E(K,28,17,28,24);
   plane=88;
   P(K,4,24,18,26,42,39,66,26,80,24,72,46,62,64,71,86,17,86,22,64,11,47);
   mirror(delegate{
      P(M,8,27,22,30,42,43,42,52,22,43,14,46);
      P(W,9,28,22,30,38,41,19,33);
      P(M,15,48,29,51,20,61);
   });
   plane=110;Di(K,42,29,14,22);Di(M,42,29,11,16);Di(W,42,29,7,10);Di(K,42,29,3,6);
   plane=145;
   mirror(delegate{P(M,20,60,13,53,12,72,16,81);});
 }
 static void Citadel(){
   plane=40; R(K,20,28,44,58); R(K,26,18,32,27); R(M,30,21,24,12);
   R(K,38,21,8,13);R(K,20,35,44,18);R(M,23,38,38,8);
   plane=80;
   mirror(delegate{
    P(K,3,15,12,15,12,22,18,22,18,15,27,15,27,34,24,39,26,81,5,81,7,39,3,34);
    P(M,5,18,10,18,10,25,21,25,21,18,24,18,24,32,17,35,5,32);
    P(W,6,19,7,30,17,33,22,32,17,35,5,32);
    P(M,9,38,17,40,17,78,9,74);P(W,9,39,11,39,11,60,9,67);
    R(K,12,45,4,12);
   });
   plane=110;P(K,16,54,23,43,61,43,68,54,62,85,22,85);
   P(M,19,53,24,46,60,46,65,53,44,57);
   P(W,20,53,24,46,48,46,40,49,25,49);
 }
 static void Chime(){
   plane=48; E(K,29,3,26,26);E(M,32,6,20,20);E(K,36,10,12,12);
   plane=83;P(K,7,81,13,60,19,54,23,31,34,17,50,17,61,31,65,54,71,60,77,81,71,87,15,87);
   P(M,18,60,22,52,26,30,36,21,47,20,53,25,44,27,34,32,27,56);
   P(W,23,50,26,31,36,22,44,21,31,30);
   P(M,47,35,55,31,60,40,61,56,51,47);
   plane=100;
   mirror(delegate{
     P(K,11,65,4,57,16,48,3,39,23,39,16,23,35,35,42,40,42,53);
     P(M,7,42,26,43,24,33,39,43,38,50,24,48);
     P(W,8,42,26,43,24,33,28,44,15,44);
     P(M,9,57,23,49,23,54);
   });
   plane=133;Di(K,42,40,10,15);Di(W,42,40,6,11);Di(K,42,40,3,6);
 }
 static void Ghost(){
   plane=44;
   P(K,7,83,16,56,7,44,25,44,49,17,71,13,82,3,77,25,63,45,79,37,70,58,63,84);
   P(M,12,74,22,56,15,47,33,44,49,22,70,17,78,11,73,24,57,43,72,43,62,58,49,66);
   P(W,26,56,40,42,51,25,69,18,57,26,48,40,36,51);
   plane=88;
   P(K,7,87,20,51,4,62,5,41,15,24,32,15,53,13,66,3,61,20,46,37,38,45,55,40,62,47,68,72,59,87);
   P(M,7,55,9,40,17,27,34,18,54,16,61,10,55,21,37,33,24,46,20,42);
   P(W,10,44,19,29,36,20,52,18,35,24,22,35,17,39);
   P(K,16,44,25,31,43,26,28,43,24,55);
   P(W,21,40,31,34,28,40);P(M,11,76,14,64,26,51,21,65);
   plane=125;P(M,50,47,66,45,79,38,72,53,61,60,54,52);
   P(K,53,48,69,47,75,43,67,52,56,54);
 }
 static void Sun(){
   plane=38;E(K,22,3,40,40);E(M,25,6,34,34); E(K,28,9,28,28);E(W,32,13,20,20);
   plane=80;
   P(K,18,85,15,55,33,37,51,37,69,55,66,85);
   mirror(delegate{
     P(K,42,40,22,31,1,11,3,37,12,46,3,44,12,59,5,59,12,72,27,81,42,72);
     P(M,41,44,19,33,5,19,7,35,24,50,13,47,9,48,15,55,26,62,12,61,18,70,31,73);
     P(W,38,44,19,33,5,19,8,27,17,36,33,44);
     P(K,28,47,12,33,17,41);
     P(W,13,49,18,54,30,59);
   });
   plane=122;Di(K,42,45,12,14);Di(M,42,45,8,11);Di(W,42,45,4,7);
 }
 static void Regent(){
   plane=31;P(K,25,73,20,44,25,23,30,30,42,2,54,30,59,23,64,44,59,73);
   P(M,32,28,42,8,52,28,43,41); P(W,34,25,42,9,42,24,36,28);
   plane=87;
   mirror(delegate{
     P(K,19,84,6,63,1,15,20,27,26,43,42,50,42,66,28,85);
     P(M,12,64,6,21,18,31,24,47,34,52,20,57,19,73);
     P(W,6,21,18,31,23,44,16,35,11,33);
     P(K,12,40,19,49,25,54,15,52);
     P(M,3,72,8,66,18,77,14,84);
   });
   plane=118;P(K,13,55,25,34,42,24,59,34,71,55,55,70,29,70);
   mirror(delegate{
     P(M,17,52,25,37,42,28,31,39,26,54);P(W,17,52,25,37,42,28,27,39);
     P(W,30,40,40,43,40,47,33,45);
   });
 }

 // Warm edge key + lower-right bounce. The same relief drives material choices
 // in each crest; never colour the roof from the tier number alone.
 static Color C(int rgb) { return Color.FromArgb(rgb>>16&255,rgb>>8&255,rgb&255); }
 static Color tone(Color a,int v) {
    return Color.FromArgb(Math.Max(0,Math.Min(255,a.R+v)),Math.Max(0,Math.Min(255,a.G+v)),Math.Max(0,Math.Min(255,a.B+v)));
 }
 struct Ramp {
    public Color ink,half,key;
    public Ramp(int k,int m,int w) { ink=C(k);half=C(m);key=C(w); }
    public Color lit(int l) { return l==K?ink:l==M?half:key; }
 }
 static readonly Ramp
    foil=new Ramp(0x271923,0xb9713f,0xffdc8c),
    ivory=new Ramp(0x251a24,0xb78866,0xffe6b1),
    iron=new Ramp(0x1e1722,0x786173,0xe7c29c),
    coal=new Ramp(0x191522,0x624b56,0xc19875),
    walnut=new Ramp(0x271624,0x965442,0xf3b570),
    amethyst=new Ramp(0x24172c,0x905883,0xffbfc5),
    garnet=new Ramp(0x2d1424,0xb24347,0xff9975),
    hearth=new Ramp(0x341524,0xe56838,0xffdc72),
    glacier=new Ramp(0x1c1c2e,0x63899c,0xe1f9e8),
    mist=new Ramp(0x161b29,0x498779,0xb2ffe1),
    teal=new Ramp(0x19192a,0x36747a,0x9cdfcb),
    enamel=new Ramp(0x1d162a,0x644779,0xe3a6de),
    satin=new Ramp(0x341323,0x9b303f,0xe7674d);
 static readonly int[] pips={0xff5364,0xff944b,0xffdc65,0x6cede1,0x73a3ff,0xe086ff};
 static Ramp crest(int t,int z,int x,int y,int l) {
    switch(t){
      case 1: return z==82 ? iron : ivory;
      case 2: return z==74 ? coal : z==109 ? walnut : foil;
      case 3: return z==32 ? (y<32?hearth:foil) : z==60 ? amethyst : z==135?hearth:enamel;
      case 4: return z==130 ? teal : glacier;
      case 5: return z==61||z==128 ? hearth : z==90 ? iron : foil;
      case 6: return z==87 && l==W && y>32 && x>21 && x<63 ? garnet : z==52 ? amethyst : enamel;
      case 7: return z==61 ? hearth : garnet;
      case 8: return z==42 ? (x>=61 && y>21?foil:ivory) : z==134 ? iron : teal;
      case 9: return z==121 ? foil : z==85 ? iron : ivory;
      case 10: return z==129 ? iron : z==79 ? garnet : z==114 ? hearth : coal;
      case 11: return z==41 ? foil : z==110 ? mist : enamel;
      case 12: return z<70?iron:foil;
      case 13: return z==133 ? hearth : z==100 ? garnet : foil;
      case 14: return z==44?teal:z==88?mist:iron;
      case 15: return z==38 ? hearth : z==122 ? ivory : foil;
      case 16: return z==31 ? amethyst : z==118 ? foil : iron;
      default: throw new ArgumentException("unmapped altar");
    }
 }
 static int pane(int d,int y,bool flash) {
    if(flash) return (y>74||d<3)?0xffffe2:d<8?0xffec96:0xffbd58;
    // Dim central room, two backlit doors + a hot reflection on the step.
    if(y>78)return d<7?0xffcd7d:0xd66234;
    if(y>74)return d<5?0xeb833f:0x9e392e;
    if(y<63)return 0x742431;
    if(y<67)return d<3?0xf78c4c:0xae412e;
    if(d==0 || d>8)return 0x762537;
    if(d==6||d==7)return 0xffbb6b;
    return y<72 ? 0xd86132:0xf99144;
 }
 static Color material(int t,int x,int y,int z,int l,bool bevel,bool under,bool rim) {
    int d=Math.Abs(42-x);
    if(z==26)return C(pane(d,y,false));
    if(z==250)return tone(C(pips[(t-1)%6]),y<94?21:-13);
    if(z==245)return foil.lit(l);
    if(z==235)return l==W?C(0xffcb85):C(0x875244);
    if(z==202)return C(0xb4764d);
    if(z==176) {
       if(l==W)return C(0xffc66d);
       if(l==M)return d<11?C(0xb45b36):C(0x6a4040);
       return C(y>=100?0x151320:0x2a1d2a);
    }
    if(z==156) {
       if(l==W && y>68)return C(0xf9b861);
       if(d<11 && y>62)return C(0xab3b37);
       return tone(satin.lit(l),x>42?-7:5);
    }
    if(z==145 && x>=17 && x<67 && y>=46)return foil.lit(l);
    var pigment=crest(t,z,x,y,l);
    if(l==K && rim && x<42 && y<70) return C(0x654040);
    if(l==K && under)return C(0x130f1e);
    if(l==K && d<18 && y>46)return C(0x3b1a2b);
    int shift=x<34?6:x>50?-9:0;
    if(l==K)return pigment.ink;
    if(bevel)return tone(pigment.lit(l),l==W?14:24);
    if(under)return tone(pigment.lit(l),-19);
    return tone(pigment.lit(l),shift);
 }
 static int val(B b,int x,int y) {
    if(x<0||y<0||x>=b.Width||y>=b.Height)return 0;
    return b.GetPixel(x,y).R;
 }
 static void LodgesAtlas(string fileName) {
    // One bank of 16 complete frames. The last cell row is reserved for
    // the shared aperture (0,432); the 48-pixel inlay is baked, not tinted.
    using(var sheet=new B(336,540)) {
       for(int t=1;t<=16;t++)using(var plate=sprite(t,0))using(var depths=sprite(t,2))
         using(var inlay=sprite(t,3))using(var door=sprite(t,4)) {
          int marks=0,open=0,foot=-1;
          int dx=84*((t-1)%4),dy=108*((t-1)/4);
          for(int y=0;y<108;y++)for(int x=0;x<84;x++) {
             int l=val(plate,x,y),z=val(depths,x,y);
             if(l==0)continue;
             foot=y;
             bool chip=val(inlay,x,y)==255;
             bool portal=val(door,x,y)==255;
             if((z==250)!=chip || (z==26)!=portal)throw new Exception("mask depth mismatch");
             if(chip) marks++;
             if(portal)open++;
             if(t==1 && portal)sheet.SetPixel(x,432+y,C(pane(Math.Abs(x-42),y,true)));
             if((sheet.GetPixel(x,432+y).A>0)!=portal)throw new Exception("inconsistent aperture");
             bool bevel=val(plate,x-1,y)<l||val(plate,x,y-1)<l;
             bool under=val(plate,x,y+1)<l||val(plate,x+1,y)<l;
             bool rim=val(plate,x-1,y)==0||val(plate,x,y-1)==0;
             sheet.SetPixel(dx+x,dy+y,material(t,x,y,z,l,bevel,under,rim));
          }
          if(marks!=48||open!=330||foot!=104)throw new Exception("invalid mask or anchor "+t);
       }
       sheet.Save(fileName,ImageFormat.Png);
    }
 }
 static uint Hash(uint n) {
    n=unchecked(n*2654435769u)^0x2a7b11c5u;
    n^=n>>17;
    n=unchecked(n*2246822519u);
    return n^(n>>13);
 }
 static void Walnut(string fileName) {
    // 24 planed boards at 1 texel/world unit. Runtime trims on the right
    // and bottom, not by scaling the grain or a historic 100-unit tile.
    int[] dyes={0x422829,0x482a2a,0x452a2b,0x44292b,0x452829,0x472a2c,0x422629,0x492b29};
    using(var wood=new B(419*4,33*6)) {
       for(int i=0;i<24;i++){
          int ox=i%4*419,oy=i/4*33;
          var body=C(dyes[i%8]);
          for(int x=0;x<419;x++)for(int y=0;y<33;y++){
             var c=x==0||y==0?C(0x372127):x==1||y==1?C(0x4d2e2b):body;
             wood.SetPixel(ox+x,oy+y,c);
          }
          for(int j=0;j<6;j++){
             uint seed=Hash((uint)(i*61+j));
             int sx=5+(int)(seed%341),sy=4+j*5+(int)((seed>>24)%3);
             int len=13+(int)((seed>>9)%121);
             for(int x=sx;x<Math.Min(419,sx+len);x++){
                int up=(j==3&&x-sx>len/3&&x-sx<len*2/3)?1:0;
                wood.SetPixel(ox+x,oy+sy-up,tone(body,j%2==0?4:-4));
             }
          }
       }
       wood.Save(fileName,ImageFormat.Png);
    }
 }
 static void Main(string[] args) {
    if(args.Length!=1 || Directory.Exists(args[0]))throw new ArgumentException("Pass one NEW output directory");
    Directory.CreateDirectory(Path.Combine(args[0],"assets/sprites"));
    Directory.CreateDirectory(Path.Combine(args[0],"assets/tiles"));
    LodgesAtlas(Path.Combine(args[0],"assets/sprites/noir_lodges.png"));
    Walnut(Path.Combine(args[0],"assets/tiles/noir_walnut.png"));
 }
}
