slint::slint! {
#[edition = "1.19"]
import { ScrollView, AboutSlint } from "std-widgets.slint";
export struct Row { num:string, title:string, artist:string, sub:string, idx:int, selected:bool, art:image, album:string, active:bool, fav:bool, words:bool }
export struct Tile { name:string, sub:string, art:image, index:int }
component T inherits Text {
 color:#202023; font-size:14px; vertical-alignment:center;overflow:elide;
}
component Icon inherits Image {
 in property<string> name;
 in property<color> ink:#242428;
 width:18px;height:18px;colorize:ink;image-fit:contain;
 source:name=="music" ? @image-url("icons/music.svg") :
 name=="expand" ? @image-url("icons/expand.svg") :
 name=="translate" ? @image-url("icons/translate.svg") :
 name=="time" ? @image-url("icons/time.svg") :
 name=="album" ? @image-url("icons/album.svg") :
 name=="artist" ? @image-url("icons/artist.svg") :
 name=="heart" ? @image-url("icons/heart.svg") :
 name=="list" ? @image-url("icons/list.svg") :
 name=="search" ? @image-url("icons/search.svg") :
 name=="plus" ? @image-url("icons/plus.svg") :
 name=="settings" ? @image-url("icons/settings.svg") :
 name=="queue" ? @image-url("icons/queue.svg") :
 name=="lyrics" ? @image-url("icons/lyrics.svg") :
 name=="mini" ? @image-url("icons/mini.svg") :
 name=="vol" ? @image-url("icons/vol.svg") :
 name=="shuffle" ? @image-url("icons/shuffle.svg") :
 name=="repeat" ? @image-url("icons/repeat.svg") :
 name=="back" ? @image-url("icons/back.svg") :
 name=="close" ? @image-url("icons/close.svg") :
 name=="play" ? @image-url("icons/play.svg") :
 name=="pause" ? @image-url("icons/pause.svg") :
 name=="prev" ? @image-url("icons/prev.svg") :
 name=="next" ? @image-url("icons/next.svg") :
 name=="star" ? @image-url("icons/star.svg") :
 name=="more" ? @image-url("icons/more.svg") :
 name=="grid" ? @image-url("icons/grid.svg") : @image-url("icons/music.svg");
}
component Btn inherits Rectangle {
 in property<string> text;
 in property<string> icon;
 in property<bool> red;
 in property<bool> muted;
 in property<bool> plain;
 in property<bool> white;
 in property<length> sz:17px;
 callback fire();
 width: text=="" ? 32px : 92px;height:32px;border-radius:16px;animate background{duration:120ms;}
 background:red ? (hit.has-hover ? #d8193d : #ec264b) : hit.has-hover ? #00000010 : plain || text=="" ? transparent : #efeff1;
 if icon!="":Icon{x:root.text=="" ? (parent.width - self.width)/2 : 13px;width:root.sz*(hit.pressed ? 0.8 : hit.has-hover ? 1.1 : 1);height:self.width;animate width{duration:120ms;easing:ease-out;}name:root.icon;ink:root.red || root.white ? #fff : root.muted ? #89898f : root.plain ? #e52346 : #28282b;}
 if text!="":T{x:root.icon=="" ? 0px : 21px;width:parent.width - self.x;text:root.text;font-size:13px;font-weight:600;horizontal-alignment:center;color:root.red || root.white ? #fff : root.plain ? #e52346 : #333336;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Nav inherits Rectangle {
 in property<string> title;
 in property<string> icon;
 in property<bool> active;
 callback fire();
 height:36px;border-radius:18px;animate background{duration:180ms;}background:active ? #00000012 : hit.has-hover ? #ffffff82 : transparent;
 Icon{x:13px;name:root.icon;ink:#ea2549;width:18px;height:18px;}
 T{x:43px;width:parent.width - 50px;text:root.title;font-weight:root.active ? 600 : 400;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Field inherits Rectangle {
 height:33px;background:#ffffffbc;border-radius:16px;border-width:1px;border-color:input.has-focus ? #ec3155 : #dedee1;
 in property<string> hint;
 in property<bool> search;
 in-out property<string> text <=> input.text;
 callback focused();callback edited(string); callback accepted;
 if search:Icon {x:9px;name:"search";ink:#808086;width:15px;height:15px;}
 T{x:input.x;width:input.width;color:#929298;font-size:13px;text:input.text=="" ? root.hint : "";}
 input:=TextInput {changed has-focus=>{if self.has-focus{root.focused();}}x:root.search ? 31px : 10px;width:parent.width - self.x - 23px;height:100%;vertical-alignment:center;color:#241f2a;single-line:true;font-size:14px;edited=>{root.edited(self.text);}accepted=>{root.accepted();}}
 if text!="":Btn {x:parent.width - 24px;width:22px;icon:"close";sz:14px;muted:true;fire=>{root.text="";root.edited("");}}
}
component Bar inherits Rectangle {
 in property<float> ratio;
 in property<color> ink:#77777d;
 callback seek(float);
 height:16px;
 Rectangle {height:4px;border-radius:2px;background:#dcdce0;}
 Rectangle {x:0;height:4px;border-radius:2px;width:parent.width * root.ratio;background:root.ink;}
 Rectangle {x:parent.width * root.ratio - 5px;width:drag.has-hover ? 13px : 9px;height:self.width;animate width{duration:120ms;}border-radius:self.width/2;background:white;border-width:1px;border-color:#c9c9cd;}
 drag:=TouchArea{mouse-cursor:pointer;moved=>{if self.pressed {root.seek(clamp(self.mouse-x / self.width,0,1));}}clicked=>{root.seek(clamp(self.mouse-x/self.width,0,1));}}
}
component Art inherits Rectangle {
 in property<image> pic;
 in property<bool> round;
 border-radius:round ? self.width/2 : 7px;clip:true;background:#eeeef0;
 if pic.width==0:Icon {name:"music";width:36%;height:36%;ink:#bcbcc0;}
 if pic.width>0:Image {source:root.pic;width:100%;height:100%;image-fit:ImageFit.cover;}
 Rectangle {border-width:1px;border-color:#0000000b;border-radius:parent.border-radius;}
}
component Transport inherits Rectangle {
 in property<string> icon;
 in property<bool> selected;
 out property<bool> over:pad.has-hover;
 in property<bool> dim;
 in property<length> size:20px;
 callback fire();
 width:42px;height:42px;border-radius:self.height/2;
 background:pad.pressed ? #ffffff41 : root.selected ? #ffffffd8 : pad.has-hover ? #ffffff22 : transparent;
 animate background {duration:145ms;easing:ease-out;}
 Icon{name:root.icon;width:root.size*(pad.pressed ? 0.72 : 1);height:self.width;
 ink:root.selected ? #37373a : root.dim && !pad.has-hover ? #ffffff87 : white;
 animate width{duration:120ms;easing:ease-out;}}
 pad:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Frost inherits Rectangle {
 border-radius:22px;
 background:@linear-gradient(150deg,#ffffff25,#ffffff12 60%,#ffffff1d);
 border-width:1px;border-color:#ffffff35;
 drop-shadow-blur:16px;drop-shadow-color:#0000001c;drop-shadow-offset-y:4px;
}
component TrackLabel inherits Rectangle {
 in property<string> title;
 in property<bool> primary;
 in property<bool> still;
 in property<length> size;
 // Fit small overflows without a marquee. Use pointer reveal for very long metadata.
 sample:=T{visible:false;text:root.title;font-size:root.size;font-weight:root.primary ? 700 : 500;letter-spacing: -0.4px;}
 property<length> fit:max(14px,root.size*clamp((root.width - 3px)/max(1px,sample.preferred-width),0.885,1));
 property<length> excess:max(0px,label.preferred-width + 2px - self.width);
 clip:true;
 label:=T {
  x:hit.has-hover ? -root.excess : 0px;y:0;
  width:hit.has-hover ? root.width + root.excess : root.width;height:100%;
  text:root.title;font-size:root.fit;
  font-weight:root.primary ? 700 : 500;letter-spacing: -0.4px;
  color:root.primary ? #ffffffef : #ffffff96;
  animate x {duration:root.still ? 0ms : hit.has-hover ? clamp(900ms,22ms*(root.excess/1px),12000ms) : 180ms;easing:ease-in-out;}
  animate width {duration:root.still || hit.has-hover ? 0ms : 180ms;}
 }
 hit:=TouchArea{}
}
component Rail inherits Rectangle {
 in property<float> ratio;
 in property<length> size:7px;
 in property<string> elapsed;
 in property<string> rest;
 in property<float> seconds;
 pure function stamp(s:float)->string {return floor(s/60)+":"+(mod(floor(s),60)<10 ? "0" : "")+mod(floor(s),60);}
 in property<bool> mini;
 callback seek(float);
 property<float> display:grip.pressed ? clamp(grip.mouse-x/self.width,0,1) : root.ratio;
 height:32px;
 Rectangle{x:0;y:parent.height/2 - self.height/2;
 width:100%;height:root.size*(grip.pressed ? 2.1 : grip.has-hover ? 1.55 : 1);
 animate height{duration:200ms;easing:ease-in-out;}
 border-radius:self.height/2;background:#ffffff38;clip:true;
 Rectangle{x:0;width:parent.width*root.display;height:100%;border-radius:parent.border-radius;background:grip.has-hover ? #fffffff0 : #ffffff9f;animate background{duration:140ms;}}
 }
 if !mini:T{x:0;y:26px;width:45%;height:18px;text:grip.pressed ? root.stamp(root.display*root.seconds) : root.elapsed;color:grip.has-hover ? #ffffffcc : #ffffff73;font-size:clamp(11px,root.size*1.75,15px);font-weight:600;}
 if !mini:T{x:parent.width*0.55;y:26px;width:45%;height:18px;text:grip.pressed ? "−"+root.stamp((1 - root.display)*root.seconds) : root.rest;color:grip.has-hover ? #ffffffcc : #ffffff73;font-size:clamp(11px,root.size*1.75,15px);font-weight:600;horizontal-alignment:right;}
 grip:=TouchArea{mouse-cursor:pointer;pointer-event(e)=>{if e.kind==PointerEventKind.up && e.button==PointerEventButton.left {root.seek(clamp(self.mouse-x/self.width,0,1));}}
 moved=>{if self.pressed && root.mini{root.seek(root.display);}}}
}

export component Studio inherits Window {
 title:"Side B";preferred-width:1180px;preferred-height:758px;
 min-width:page==4 ? 520px : 930px;min-height:page==4 ? 114px : 610px;background:#fff;
 in property<[Row]> songs;
 in property<[Tile]> albums;
 in property<[int]> picks;
 in property<[string]> lists;
 in property<bool> can-read;
 in property<bool> can-script;
 in property<bool> can-effect;
 in property<bool> hosted;
 in property<[string]> scripts;
 in property<[string]> effects;
 in property<[string]> devices;
 in property<string> device;
 in property<string> speed;
 in property<string> delay;
 in property<string> chosen;
 in property<[int]> eq;
 in property<image> cover;
 in property<image> hero;
 in property<string> current;
 in property<string> artist;
 in property<string> actual;
 in property<string> actual-sub;
 in property<string> mode;
 in property<string> group;
 in property<string> count;
 in property<string> status;
 in property<float> position;
 in property<float> volume;
 in property<bool> playing;
 in property<bool> favorite;
 in property<bool> now-fav;
 in property<string> heading;
 in property<string> subtitle;
 in property<int> chunk;
 in property<int> chunks;
 in-out property<int> page:12;
 in property<image> glass;
 in property<image> ambient;
 in property<bool> sampling;
 in-out property<bool> panel;
 in property<[Tile]> upcoming;
 in property<int> queue-first;
 in property<int> queue-count;
 in-out property<length> queue-y <=> queue-scroll.content-y;
 callback queue-window();
 in property<image> queue-glass;
 in property<bool> queue-sampling;
 property<length> q-width:root.page==2 ? clamp(336px,root.width*0.392,580px) : 336px;
 property<length> q-left:root.page==2 ? root.width*0.5 + (root.text-w - root.q-width)/2 : root.width - 354px;
 property<length> q-top:root.page==2 ? max(26px,root.height*0.0875) : 16px;
 property<length> q-height:root.page==2 ? root.height - root.q-top - max(84px,root.q-top) : root.height - 112px;
 out property<float> queue-left:root.q-left/1px;
 out property<float> queue-top:root.q-top/1px;
 out property<float> queue-width:root.q-width/1px;
 out property<float> queue-height:root.q-height/1px;
 in property<int> cursor;
 in property<image> field;
 in property<image> previous-view;
 in property<image> return-view;
 in property<image> return-cover;
 in property<bool> lift-cover;
 in property<bool> retracting;
 in property<float> return-x;
 in property<float> return-size;
 out property<float> cover-x:root.center-x/root.width;
 out property<float> cover-size:root.deck-w/root.height*(root.playing ? 1 : 0.732);
 out property<float> retreat:root.retracting ? 1 : 0;
 animate retreat{duration:root.retracting || root.still ? 0ms : 410ms;easing:cubic-bezier(0.24,0.76,0.21,1);}
 in property<image> large-art;
 in property<image> outgoing;
 in property<bool> changing;
 in property<bool> unfolding;
 in property<float> duration-s;
 out property<float> expansion:root.unfolding ? 0 : 1;
 animate expansion {duration:root.unfolding || root.still ? 0ms : 480ms;easing:cubic-bezier(0.21,0.78,0.22,1);}
 out property<float> dissolve:root.changing ? 0 : 1;
 animate dissolve {duration:root.changing || root.still ? 0ms : 360ms;easing:ease-out;}
 property<bool> controls:true;
 property<bool> darken:root.page==2 && !root.controls;
 Timer{running:root.page==2 && root.controls;interval:2800ms;triggered=>{root.controls=false;}}

 in property<image> caption;
 in property<image> lit;
 in property<float> lit-y;
 in property<float> lit-h;
 in property<string> performer;
 in property<string> elapsed;
 in property<string> rest;
 in property<bool> has-lyrics;
 in property<bool> has-translation;
 in property<bool> translation;
 in property<bool> attached;
 in property<bool> crisp;
 in property<int> zoom;
 in-out property<bool> show-words:true;
 in-out property<bool> song-menu:false;
 in-out property<bool> volume-menu:false;
 in property<image> frosted;
 callback reader(string,float);
 function toggle-words(){
   if root.panel{root.panel=false;root.show-words=true;}
   else if root.has-lyrics{root.show-words=!root.show-words;}
   else if root.can-read{root.action("attach",0);}
 }
 callback frost();
 changed show-words=>{root.reader("reset",0);}
 property<length> deck-w:min(self.width*0.37,self.height*0.42);
 property<length> center-x:(root.has-lyrics && root.show-words) || root.panel ? root.width*0.25 : root.width*0.5;
 property<length> artwork-y:root.height*0.38;
 property<length> meta-y:root.height*0.634;
 property<length> text-w:min(self.width*0.4375,self.height*0.84);
 out property<float> column-width:text-w/1px;
 out property<float> song-size:clamp(29px,min(self.width*0.038,self.height*0.054),76px)/1px;
 property<length> menu-width:274px;
 property<length> menu-height:root.can-read ? 346px : 108px;
 property<length> menu-x:root.center-x + root.deck-w/2 - 34px;
 property<length> menu-y:min(root.meta-y + 9px,root.height - root.menu-height - 24px);
 out property<float> popup-left:menu-x/1px;
 out property<float> popup-top:menu-y/1px;
 out property<float> popup-width:menu-width/1px;
 out property<float> popup-height:menu-height/1px;
 animate center-x{duration:root.still ? 0ms : 490ms;easing:cubic-bezier(0.2,0.82,0.16,1);}
 property<float> show-sheet:root.song-menu ? 1 : 0;
 animate show-sheet{duration:root.still ? 0ms : 250ms;easing:cubic-bezier(0.18,0.9,0.28,1);}

 in property<bool> still;
 property<length> dock-w:min(846px,root.width - root.side - 38px);
 property<length> dock-x:root.side + (root.width - root.side - dock-w)/2;
 property<length> dock-y:root.height - 94px;
 out property<float> lens-left:dock-x/1px;
 out property<float> lens-top:dock-y/1px;
 out property<float> lens-width:dock-w/1px;
 callback refract();
 changed width=>{root.refract();}
 changed height=>{root.refract();}
 changed panel=>{root.refract();if root.panel{root.song-menu=false;root.volume-menu=false;}else{root.queue-window();}}
 property<float> modal:root.drawer || root.create ? 1 : 0;
 animate modal{duration:root.still ? 0ms : 180ms;easing:ease-out;}
 changed drawer=>{root.refract();}
 changed create=>{root.refract();}
 property<bool> entering:false;
 property<float> reveal:entering ? 0 : 1;
 animate reveal {duration:root.entering || root.still ? 0ms : 280ms;easing:ease-out;}
 changed page=>{root.controls=true;root.panel=false;root.song-menu=false;root.volume-menu=false;root.entering=!root.still;root.refract();}
 Timer{running:root.entering;interval:16ms;triggered=>{root.entering=false;}}

 changed reveal=>{if root.reveal==1 {root.refract();}}

 in-out property<string> target;
 in-out property<string> query;
 in-out property<bool> drawer;
 in-out property<bool> create;
 in property<string> detail-by;
 in-out property<bool> confirm-delete;
 property<length> side:page==4 ? 0px : clamp(self.width*0.19,197px,238px);
 property<int> columns:max(3,round((self.width - self.side - 42px)/185px));
 property<length> w:floor((self.width - self.side - 62px - (columns - 1)*20px - 12px)/columns / 1px)*1px;
 property<bool> grid:page==0 || page==9 || page==10;
 property<bool> table:page==1 || page==11;
 callback action(string,int);
 callback named(string,string);
 forward-focus:keys;
 keys:=FocusScope {key-pressed(e)=>{
 if root.page==2{
   if e.text==Key.Escape{if root.song-menu{root.song-menu=false;}else if root.panel{root.panel=false;}else if root.volume-menu{root.volume-menu=false;}else{root.action("listen",0);}return accept;}
   if e.text==Key.DownArrow || e.text==Key.UpArrow{root.reader("scroll",e.text==Key.DownArrow ? -100 : 100);return accept;}
   if e.text=="l" && root.has-lyrics{root.toggle-words();return accept;}
   if e.text=="f" || e.text==Key.F11{root.action("full",0);return accept;}
   if e.text==Key.Return{root.action("toggle",0);return accept;}
 }
 if e.text==" "{root.action("toggle",0);return accept;}
 if e.text==Key.DownArrow{root.action("step",1);return accept;}
 if e.text==Key.UpArrow{root.action("step",-1);return accept;}
 if e.text==Key.Return{root.action("enter",0);return accept;}
 if e.text==Key.Escape{if root.panel{root.panel=false;}else if root.create{root.create=false;}else if root.drawer{root.drawer=false;}else{root.action("back",0);}return accept;}
 if e.text==Key.RightArrow{root.action("next",1);return accept;}
 if e.text==Key.LeftArrow{root.action("next",-1);return accept;}
 return reject;}}
 if page!=4 && page!=2:Rectangle{x:0;y:0;width:root.side;height:100%;background:#f4f4f6;
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;opacity:0.085;}
 Rectangle{x:parent.width - 1px;width:1px;background:#dedee0;}
 Rectangle{x:21px;y:21px;width:29px;height:29px;border-radius:7px;background:@linear-gradient(150deg,#ff5471,#e71b40);Icon{name:"music";ink:white;width:21px;height:21px;}}
 T{x:59px;y:17px;height:36px;text:"Side B";font-weight:800;font-size:22px;letter-spacing:-0.6px;}
 Field{x:15px;y:69px;width:parent.width - 30px;search:true;hint:"搜索";focused=>{if root.query==""{root.action("nav",8);}}text <=> root.query;edited(s)=>{root.named("search",s);}accepted=>{root.action("enter",0);keys.focus();}}
 Nav{x:11px;y:111px;width:parent.width - 24px;title:"主页";active:root.page==12;icon:"grid";fire=>{keys.focus();root.action("nav",7);}}
 ScrollView{x:8px;y:158px;width:parent.width - 16px;height:parent.height - 219px;content-height:365px + max(0,root.lists.length - 6)*37px;horizontal-scrollbar-policy:always-off;
 T{x:14px;y:3px;height:25px;text:"资料库";font-size:12px;font-weight:700;color:#808086;}
 for item[i] in ["最近添加","艺人","专辑","歌曲","喜欢的歌曲","最近播放","常听歌曲"]:Nav{
 x:3px;y:32px + i*37px;width:root.side - 27px;title:item;icon:["time","artist","album","music","heart","list","star"][i];
 active:i==0 ? root.page==0 : i==1 ? root.page==10 : i==2 ? root.page==9 : root.page==1 && root.group==["","","","全部歌曲","我喜欢的","最近播放","常听歌曲"][i];
 fire=>{keys.focus();root.action("nav",i);}
 }
 Rectangle{x:14px;y:306px;height:1px;width:root.side - 48px;background:#dfdfe2;}
 T{x:14px;y:319px;height:30px;text:"播放列表";font-size:12px;font-weight:700;color:#808086;}
 Btn{x:root.side - 60px;y:318px;icon:"plus";plain:true;fire=>{root.create=true;root.target="";root.confirm-delete=false;}}
 for name[i] in root.lists:Rectangle{x:3px;y:356px + (i - 6)*37px;width:root.side - 27px;height:36px;visible:i>=6;
 Nav{width:100%;title:name;icon:"list";active:root.page==1 && root.group==name;fire=>{keys.focus();root.named("list",name);}}}
 if root.lists.length<=6:Btn{x:8px;y:354px;width:148px;text:"新建播放列表";icon:"plus";plain:true;fire=>{root.create=true;root.target="";}}
 }
 Rectangle{x:17px;y:parent.height - 58px;height:1px;width:parent.width - 34px;background:#dedee2;}
 Nav{x:11px;y:parent.height - 47px;width:parent.width - 23px;title:"设置";icon:"settings";active:root.page==3 || (root.page>=5 && root.page<=8);fire=>{root.action("page",3);}}
 }
 if page!=4 && page!=2:Rectangle{x:root.side + 31px;y:24px + (1 - root.reveal)*15px;opacity:0.4 + 0.6*root.reveal;width:parent.width - root.side - 62px;height:parent.height - (root.grid || root.table || root.page==12 ? 30px : 115px);
 if root.page==13:Rectangle{
 T{x:0;y:0;height:46px;text:"搜索";font-size:30px;font-weight:800;}
 T{x:0;y:55px;height:24px;text:"浏览分类";font-size:19px;font-weight:700;}
 if root.can-read:Btn{x:parent.width - 105px;y:51px;plain:true;width:105px;icon:"lyrics";text:"有歌词";fire=>{keys.focus();root.query="has:lyrics";root.named("search",root.query);}}
 for c[i] in ["喜欢的歌曲","常听歌曲","最近播放","艺人","专辑","最近添加","长篇曲目","从未播放","全部歌曲"]:Rectangle{
 x:mod(i,3)*(self.width + 16px);y:96px + floor(i/3)*(self.height + 16px);
 width:(parent.width - 32px)/3;height:min((parent.height - 145px)/3,self.width*0.55);
 background:[#dc244f,#6250b7,#cd541b,#176fa6,#a83677,#188474,#34406d,#7c5b45,#384b54][i];border-radius:13px;clip:true;
 Art{x:parent.width*0.56;y:parent.height*0.21;width:parent.width*0.49;height:self.width;pic:root.albums[i].art;}
 Rectangle{background:@linear-gradient(90deg,#00000038,#0000);}
 T{x:15px;y:12px;width:parent.width - 20px;height:30px;text:c;color:white;font-size:19px;font-weight:800;}
 Rectangle{background:cat.has-hover ? #fff2 : transparent;animate background{duration:150ms;}}
 cat:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();if i==6 || i==7{root.query=i==6 ? "sec>=300" : "!plays>=1";root.named("search",root.query);}else{root.action("nav",[4,6,5,1,2,0,0,0,3][i]);}}}
 }
 }
 if root.page==12:Rectangle{
 home:=Rectangle{
 property<int> cols:clamp(floor(parent.width/208px),3,6);
 property<length> tile:(parent.width - 14px - (cols - 1)*18px)/cols;
 property<length> tall:tile*1.18;
 T{x:0;y:0;height:50px;text:"主页";font-size:31px;font-weight:800;}
 Btn{x:parent.width - 126px;y:8px;width:122px;text:"随机播放";icon:"shuffle";plain:true;fire=>{root.action("random",0);}}
 if root.albums.length==0:Btn{text:"添加音乐文件夹";width:160px;red:true;fire=>{root.action("folder",0);}}
 if root.albums.length>0:ScrollView{
 x:0;y:58px;width:100%;height:parent.height - 58px;horizontal-scrollbar-policy:always-off;
 scrolled=>{root.refract();}
 content-height:home.tall + 225px + ceil(min(root.albums.length,root.columns*2)/root.columns)*(root.w + 67px);
 T{x:0;y:0;height:42px;text:"为你精选";font-size:21px;font-weight:700;}
 for idx[i] in root.picks:Rectangle{
 property<Tile> a:root.albums[idx];
 visible:i<home.cols;
 x:i*(home.tile + 18px);y:50px;width:home.tile;height:home.tall;
 border-radius:14px;clip:true;background:#eeeef0;
 property<length> grow:featurehit.has-hover || play.has-hover ? 10px : 0px;
 animate grow {duration:root.still ? 0ms : 270ms;easing:ease-out;}
 Art{width:parent.width + parent.grow;height:parent.height + parent.grow;pic:a.art;}
 Rectangle{background:@linear-gradient(180deg,#0000 30%,#00000018 52%,#000000ce 100%);}
 T{x:15px;y:parent.height - 63px;width:parent.width - 26px;height:30px;font-size:18px;font-weight:800;color:white;text:a.name;}
 T{x:15px;y:parent.height - 34px;width:parent.width - 26px;height:20px;font-size:13px;color:#ffffffdc;text:a.sub;}
 featurehit:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("album",idx);}}
 play:=TouchArea{x:parent.width - 50px;y:12px;width:38px;height:38px;mouse-cursor:pointer;clicked=>{root.action("tile-play",idx);}
 Rectangle{opacity:featurehit.has-hover || play.has-hover ? 1 : 0;animate opacity{duration:160ms;}border-radius:19px;background:#ffffffda;Icon{name:"play";}}}
 }
 T{x:0;y:home.tall + 77px;height:40px;text:"最近添加";font-size:21px;font-weight:700;}
 Btn{x:root.width - root.side - 166px;y:home.tall + 81px;text:"查看全部";plain:true;fire=>{root.action("nav",0);}}
 for a[i] in root.albums:Rectangle{
 visible:i<root.columns*2;
 x:mod(i,root.columns)*(root.w + 20px);y:home.tall + 125px + floor(i/root.columns)*(root.w + 67px);width:root.w;height:root.w + 54px;
 Art{x:0;y:0;width:root.w;height:root.w;pic:a.art;}
 T{x:0;y:root.w + 6px;height:20px;width:100%;text:a.name;font-weight:600;}
 T{x:0;y:root.w + 26px;height:20px;width:100%;text:a.sub;font-size:13px;color:#77777d;}
 TouchArea{mouse-cursor:pointer;clicked=>{root.action("album",i);}}
 }
 }
 }
 }

 if root.grid || root.table:Rectangle{height:parent.height - (root.chunks>1 ? 94px : 0px);y:0;
 property<length> offset:root.page==11 ? 106px : 0px;
 if root.page==11:Art{x:0;y:1px;width:163px;height:163px;pic:root.hero;}
 if root.page==11:T{x:185px;y:58px;height:24px;width:parent.width - 200px;color:#ec264b;font-size:17px;text:root.detail-by;}
 if root.page==11:Btn{x:parent.width - 94px;y:4px;icon:"back";text:"返回";plain:true;fire=>{root.action("back",0);}}
 T{x:root.page==11 ? 185px : 0px;y:root.page==11 ? 11px : 0px;height:46px;width:parent.width - 286px;text:root.heading;font-size:28px;font-weight:800;letter-spacing:-0.7px;}
 T{x:root.page==11 ? 186px : 1px;y:root.page==11 ? 87px : 46px;height:21px;width:parent.width - 280px;text:root.subtitle;font-size:13px;color:#85858c;}
 Btn{x:root.page==11 ? 185px : parent.width - 250px;y:root.page==11 ? 129px : 13px;width:101px;text:"播放全部";icon:"play";sz:13px;red:true;fire=>{root.action("all",0);}}
 Btn{x:root.page==11 ? 295px : parent.width - 140px;y:root.page==11 ? 129px : 13px;width:101px;text:"随机播放";icon:"shuffle";sz:15px;fire=>{root.action("random",0);}}
 Btn{x:root.page==11 ? 403px : parent.width - 32px;y:root.page==11 ? 129px : 13px;icon:"more";plain:true;fire=>{root.drawer=true;root.confirm-delete=false;}}
 Rectangle{x:0;y:80px + parent.offset;width:100%;height:1px;background:#e7e7ea;}
 if root.chunks>1:Rectangle{x:0;y:parent.height - 36px;height:34px;width:100%;
 Btn{x:parent.width/2 - 160px;text:"上一页";plain:true;fire=>{root.action("chunk",-1);}}
 T{x:parent.width/2 - 59px;width:118px;text:(root.chunk+1)+"  /  "+root.chunks;horizontal-alignment:center;}
 Btn{x:parent.width/2 + 68px;text:"下一页";plain:true;fire=>{root.action("chunk",1);}}}
 if root.grid:Rectangle{x:0;y:101px;width:parent.width;height:parent.height - (root.chunks>1 ? 142px : 101px);
 gridview:=ScrollView{x:0;y:0;height:100%;width:100%;horizontal-scrollbar-policy:always-off;scrolled=>{root.refract();}content-height:102px + ceil(root.albums.length/root.columns)*(root.w + 73px);
 for a[i] in root.albums:Rectangle{
 x:mod(i,root.columns)*(root.w + 20px);y:floor(i/root.columns)*(root.w + 73px);
 width:root.w;height:self.width + 64px;
 Art{x:0;y:0;width:parent.width;height:parent.width;pic:a.art;round:root.page==10;}
 T{x:1px;y:parent.width + 7px;width:parent.width - 2px;height:20px;text:a.name;font-weight:600;font-size:14px;horizontal-alignment:root.page==10 ? center : left;}
 T{x:1px;y:parent.width + 28px;width:parent.width - 2px;height:18px;text:a.sub;color:#848489;font-size:13px;horizontal-alignment:root.page==10 ? center : left;}
 card:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("album",i);}}
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:160ms;}x:0;y:0;width:parent.width;height:parent.width;border-radius:root.page==10 ? self.width/2 : 7px;background:#0000002b;}
 playhit:=TouchArea{x:parent.width - 50px;y:parent.width - 50px;width:42px;height:42px;mouse-cursor:pointer;
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:180ms;}width:36px;height:36px;border-radius:18px;background:#fffffff0;Icon{name:"play";ink:#ec264b;}}
 clicked=>{root.action("tile-play",i);}}
 }
 }
 }

 if root.table:Rectangle{x:0;y:82px + parent.offset;width:100%;height:parent.height - parent.offset - (root.chunks>1 ? 120px : 82px);
 for k[i] in ["歌曲","艺人","专辑","时长"]:T{x:[56px,parent.width * 0.39,parent.width * 0.60,parent.width - 115px][i];y:0;height:36px;width:110px;font-size:12px;font-weight:600;color:#737378;text:k;}
 ScrollView{x:0;y:38px;height:parent.height - 38px;width:100%;scrolled=>{root.refract();}content-height:102px + root.songs.length*53px;horizontal-scrollbar-policy:always-off;
 for song[i] in root.songs:Rectangle{x:0;y:i*53px;width:root.width - root.side - 76px;height:53px;border-radius:6px;background:song.selected ? #fce6ea : hit.has-hover ? #f0f0f3 : mod(i,2)==0 ? #f8f8fa : #fff;
 Art{x:8px;width:36px;height:36px;pic:song.art;}
 T{x:56px;width:parent.width * 0.39 - (song.words ? 92px : 66px);text:song.title;color:song.active ? #e12349 : #222225;font-weight:600;font-size:13px;}
 T{x:parent.width * 0.39;width:parent.width * 0.2;text:song.artist;color:#68686d;font-size:13px;}
 T{x:parent.width * 0.6;width:parent.width * 0.4 - 122px;text:song.album;color:#68686d;font-size:13px;}
 T{x:parent.width - 105px;width:48px;text:song.sub;color:#737378;font-size:12px;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("play",song.idx);}}
 if song.words:Btn{x:parent.width*0.39 - 36px;icon:"lyrics";sz:15px;plain:song.active;muted:!song.active;
 fire=>{keys.focus();if !song.active{root.action("play",song.idx);}root.show-words=true;root.action("listen",0);}}
 Btn{x:parent.width - 64px;icon:"heart";sz:15px;plain:song.fav;muted:!song.fav;fire=>{root.action("like",song.idx);}}
 Btn{x:parent.width - 32px;icon:"more";plain:true;fire=>{root.action("focus",song.idx);root.drawer=true;root.confirm-delete=false;}}
 }
 }
 }
 if root.songs.length==0 && root.albums.length==0:Rectangle{x:0;y:108px;width:100%;height:parent.height - 110px;background:white;
 Icon{y:parent.height/2 - 96px;width:52px;height:52px;ink:#bbbcc1;name:"music";}
 T{y:parent.height/2 - 30px;height:28px;text:root.query!="" ? "没有符合条件的歌曲" : "这里还没有音乐";horizontal-alignment:center;font-size:18px;font-weight:700;}
 Btn{y:parent.height/2 + 16px;text:"添加音乐文件夹";width:150px;red:true;fire=>{root.action("folder",0);}}
 }
 }
 if root.page==3 || (root.page>=5 && root.page<=8):Rectangle{
 T{x:0;y:0;height:48px;text:"设置";font-size:28px;font-weight:800;}
 if root.hosted:Btn{x:parent.width - 135px;y:6px;width:132px;text:"返回基础版";plain:true;icon:"back";fire=>{root.action("quit",0);}}
 for k[i] in ["均衡器","音频输出","脚本","VST3","关于"]:Btn{visible:(i!=2 || root.can-script) && (i!=3 || root.can-effect);x:(i - (i>2 && !root.can-script ? 1 : 0) - (i>3 && !root.can-effect ? 1 : 0))*106px;y:62px;text:k;red:[3,8,6,7,5][i]==root.page;fire=>{root.action("page",[3,8,6,7,5][i]);}}
 Rectangle{x:0;y:110px;height:1px;background:#e1e1e4;}
 if root.page==3:Rectangle{x:0;y:128px;width:100%;height:parent.height - 150px;
 T{x:0;y:0;height:36px;text:"十段均衡器";font-size:17px;font-weight:700;}
 Btn{x:parent.width - 108px;y:0;text:"恢复默认";plain:true;fire=>{root.action("flat",0);}}
 for v[i] in root.eq:Rectangle{x:i*parent.width/10;y:54px;width:parent.width/10;height:parent.height - 74px;
 T{height:26px;y:0;text:v+" dB";font-size:12px;color:#78787f;horizontal-alignment:center;}
 Rectangle{y:38px;width:5px;height:parent.height - 82px;background:#e5e5e7;border-radius:3px;}
 Rectangle{y:38px + (parent.height - 82px)*(12 - v)/24;width:5px;height:(parent.height - 82px)*(12 + v)/24;background:#ef3151;border-radius:3px;}
 Rectangle{y:29px + (parent.height - 82px)*(12 - v)/24;width:19px;height:19px;border-radius:10px;background:white;border-width:1px;border-color:#cacacf;}
 T{y:parent.height - 30px;height:23px;text:["31","62","125","250","500","1k","2k","4k","8k","16k"][i];horizontal-alignment:center;}
 TouchArea{moved=>{if self.pressed{root.action("eq",i*100+round(24*clamp((self.mouse-y - 38px)/(self.height - 82px),0,1)));}}clicked=>{root.action("eq",i*100+round(24*clamp((self.mouse-y - 38px)/(self.height - 82px),0,1)));}}
 }}
 if root.page==5:Rectangle{x:0;y:136px;width:100%;height:parent.height - 140px;
 T{x:0;y:0;height:36px;text:"Side B Studio   0.5.0";font-size:22px;font-weight:700;}
 T{x:0;y:45px;width:100%;height:98px;text:"本地资料库 · Studio 扩展\n空格键播放或暂停，左右方向键切歌\n搜索支持 artist:、album:、ext:、plays>=、sec>=，用 & 和 | 组合条件。";}
 Btn{x:0;y:163px;width:136px;text:"添加音乐文件夹";fire=>{root.action("folder",0);}}
 Btn{x:148px;y:163px;text:"重新扫描";fire=>{root.action("scan",0);}}
 Btn{x:250px;y:163px;text:"退出";fire=>{root.action("quit",0);}}
 AboutSlint{x:0;y:220px;width:300px;height:110px;}
 }
 if root.page>=6:Rectangle{x:0;y:129px;width:100%;height:parent.height - 145px;
 T{x:0;y:0;width:100%;height:52px;wrap:word-wrap;text:root.page==6 ? "单击运行隔离脚本。仅提供所选歌曲信息及均衡器参数，默认禁网。" : root.page==7 ? "使用 effects 文件夹中的立体声 VST3 效果器。下次播放生效。" : "选择下次播放使用的输出设备。点击速度值恢复原速。";}
 if root.page!=6:Btn{x:0;y:59px;width:180px;text:root.page==8 ? "系统默认输出" : "关闭效果器";red:root.page==8 ? root.device=="" : root.chosen=="";fire=>{root.named(root.page==8 ? "device" : "effect","");}}
 property<[string]> items:root.page==6 ? root.scripts : root.page==7 ? root.effects : root.devices;
 ScrollView{x:0;y:103px;height:parent.height - 161px;width:100%;content-height:parent.items.length * 44px;
 for v[i] in parent.items:Btn{x:0;y:i*44px;width:560px;text:v;red:root.page==8 ? root.device==v : root.chosen==v;fire=>{root.named(root.page==8 ? "device" : root.page==6 ? "script" : "effect",v);}}}
 if root.page==8:HorizontalLayout{x:0;y:parent.height - 44px;height:32px;width:316px;spacing:8px;for v[i] in ["减速",root.speed,"加速"]:Btn{text:v;fire=>{root.action("speed",i - 1);}}}
 }
 }
 }
 if page==2:Rectangle{
 background:#333336;clip:true;
 Image{source:root.field;image-fit:fill;width:100%;height:100%;}
 if root.expansion<0.99:Image{source:root.previous-view;image-fit:fill;width:100%;height:100%;opacity:1 - root.expansion;}
 if root.panel:TouchArea{clicked=>{root.panel=false;}}
 if root.has-lyrics:Rectangle{
  x:parent.width*0.50 + 2px + 18px*(1 - self.opacity);y:0;width:root.text-w;height:100%;
  opacity:root.show-words && !root.panel ? root.expansion : 0;visible:!root.queue-sampling && self.opacity>0.001;
  animate opacity{duration:root.still ? 0ms : 215ms;easing:ease-out;}
  Image{source:root.caption;image-fit:fill;width:100%;height:100%;}
  if root.lit.width>0:Image{source:root.lit;image-fit:fill;width:100%;y:parent.height*root.lit-y;height:parent.height*root.lit-h;}
  TouchArea{enabled:root.show-words && !root.panel;mouse-cursor:pointer;
    changed has-hover=>{if !self.has-hover{root.reader("leave",0);}}
    moved=>{root.reader("move",self.mouse-y/1px);}
    clicked=>{root.reader("click",self.mouse-y/1px);}
    scroll-event(e)=>{root.reader("scroll",e.delta-y/1px);return accept;}
  }
 }
 Rectangle{
 visible:!root.lift-cover;
 x:root.center-x*root.expansion + (root.dock-x + 228px)*(1 - root.expansion) - self.width/2;
 y:root.artwork-y*root.expansion + (root.dock-y + 36px)*(1 - root.expansion) - self.height/2;
 property<float> strength:root.playing ? 1 : 0.732;
 animate strength{duration:root.still ? 0ms : 480ms;easing:cubic-bezier(0.21,0.84,0.17,1);}
 width:root.deck-w*self.strength*root.expansion + 54px*(1 - root.expansion);
 height:self.width;
 border-radius:root.deck-w*0.026;background:#ffffff0c;
 drop-shadow-blur:self.width*0.095;drop-shadow-offset-y:self.width*0.035;drop-shadow-color:root.playing ? #00000052 : #00000027;
 if root.large-art.width>0:Art{width:100%;height:100%;pic:root.large-art;border-radius:parent.border-radius;}
 if root.outgoing.width>0 && root.dissolve<1:Art{width:100%;height:100%;pic:root.outgoing;border-radius:parent.border-radius;opacity:1 - root.dissolve;}
 if root.large-art.width==0:Icon{name:"music";width:47%;height:47%;ink:#ffffff26;}
 TouchArea{mouse-cursor:pointer;clicked=>{root.toggle-words();}}
 }
 Rectangle{x:root.center-x - self.width/2;y:root.meta-y + 20px*(1 - root.expansion);width:root.deck-w;height:root.height*0.18;opacity:root.expansion;
 property<length> msg:clamp(16px,root.height*0.0225,32px);
 TrackLabel{x:0;y:0;width:parent.width - 38px;height:parent.msg*1.21;title:root.actual;primary:true;size:parent.msg;still:root.still;}
 TrackLabel{x:0;y:parent.msg*1.12;width:parent.width - 38px;height:parent.msg*1.17;title:root.performer;size:parent.msg;still:root.still;}
 Transport{x:parent.width - 36px;y:parent.msg*1.18 - self.height/2;icon:"more";size:21px;
 fire=>{root.panel=false;root.volume-menu=false;root.frost();root.song-menu=true;}}
 Rail{x:0;y:parent.height*0.384 - self.height/2;width:100%;size:clamp(5px,root.height*0.008,10px);ratio:root.position;elapsed:root.elapsed;rest:root.rest;seconds:root.duration-s;
 seek(v)=>{root.action("seek",round(v*1000));}}
 for control[i] in ["shuffle","prev",root.playing ? "pause" : "play","next","repeat"]:Transport{
  x:parent.width*[0.035,0.26,0.5,0.74,0.965][i] - self.width/2;y:parent.height*0.71 - self.height/2;
  icon:control;selected:(i==0 && root.mode=="随机播放") || (i==4 && root.mode=="单曲循环");
  dim:i==0 || i==4;size:clamp(24px,root.deck-w*0.094,48px)*(i==0 || i==4 ? 0.52 : 1);
  width:self.size + 20px;height:self.width;
  fire=>{root.action(["shuffle","next","toggle","next","repeat"][i],i==1 ? -1 : 1);}
 }
 }
 corner:=TouchArea{x:0;y:0;width:195px;height:93px;}
 Frost{x:16px;y:15px;width:132px;height:42px;opacity:(!root.darken || corner.has-hover || backbtn.over || expandbtn.over || minibtn.over) ? root.expansion : 0;
 animate opacity {duration:root.still ? 0ms : 220ms;easing:ease-out;}
 backbtn:=Transport{x:3px;icon:"back";fire=>{root.action("listen",0);}}
 expandbtn:=Transport{x:45px;icon:"expand";size:17px;fire=>{root.action("full",0);}}
 minibtn:=Transport{x:87px;icon:"mini";size:18px;fire=>{root.action("page",4);}}
 }
 Frost{x:18px;y:parent.height - 59px;opacity:root.expansion*(root.volume-menu ? 1 : 0.76);width:root.volume-menu ? 224px : 46px;height:44px;animate width{duration:root.still ? 0ms : 220ms;easing:ease-out;}
 Transport{x:2px;icon:"vol";dim:root.volume==0;fire=>{root.volume-menu=!root.volume-menu;}}
 if root.volume-menu:Rail{x:50px;width:max(1px,parent.width - 75px);ratio:root.volume;size:6px;mini:true;seek(v)=>{root.action("volume",round(v*100));}}
 }
 Frost{opacity:root.expansion;x:parent.width - self.width - 14px;y:parent.height - 56px;width:!root.can-read ? 48px : root.has-translation && !root.panel && root.show-words ? 132px : 90px;
 animate width{duration:root.still ? 0ms : 195ms;easing:ease-out;}height:44px;
 if root.has-translation && !root.panel && root.show-words:Transport{x:3px;icon:"translate";selected:root.translation;fire=>{root.action("translation",0);}}
 Transport{x:root.can-read ? parent.width - 87px : 3px;icon:"queue";selected:root.panel;fire=>{root.action("panel",0);}}
 if root.can-read:Transport{x:parent.width - 45px;icon:root.has-lyrics ? "lyrics" : "plus";selected:root.show-words && root.has-lyrics && !root.panel;fire=>{root.toggle-words();}}
 }
 if root.can-read && !root.has-lyrics:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:158px;text:"选择本地歌词";icon:"plus";white:true;plain:true;fire=>{root.action("attach",0);}}
 if root.song-menu:TouchArea{clicked=>{root.song-menu=false;}}
 if root.show-sheet>0 && !root.sampling:Rectangle{
   width:root.menu-width*(0.62 + root.show-sheet*0.38);height:root.menu-height*(0.31 + root.show-sheet*0.69);
   x:root.menu-x;y:root.menu-y + (1 - root.show-sheet)*(root.meta-y - root.menu-y);
   opacity:min(1,root.show-sheet*1.6);
   border-radius:32px;background:#303035ce;
   drop-shadow-color:#00000051;drop-shadow-blur:24px;drop-shadow-offset-y:7px;
   Rectangle{border-radius:parent.border-radius;clip:true;
    Image{source:root.frosted;width:100%;height:100%;image-fit:fill;}
    Frost{width:100%;height:100%;border-radius:parent.border-radius;}
    TouchArea{}
    Rectangle{x:0;y:0;opacity:root.show-sheet*root.show-sheet;
     for label[i] in [root.now-fav ? "取消喜欢" : "喜欢歌曲","选择本地歌词",root.attached ? "恢复自动匹配" : "重新读取歌词",root.crisp ? "恢复背景行虚化" : "让所有歌词清晰",root.still ? "开启动画" : "减少动态效果"]:Rectangle{
       visible:root.can-read || i==0 || i==4;
       x:10px;y:11px + (root.can-read ? i : i/4)*43px;width:root.menu-width - 20px;height:42px;border-radius:18px;background:entry.has-hover ? #ffffff24 : transparent;
       Icon{x:16px;name:["heart","lyrics","repeat","grid","settings"][i];ink:white;width:17px;height:17px;}
       T{x:47px;text:label;color:white;font-size:15px;font-weight:600;}
       entry:=TouchArea{mouse-cursor:pointer;clicked=>{root.song-menu=false;root.action(["like-now","attach","reload","crisp","motion"][i],0);}}
     }
     if root.can-read:Rectangle{x:23px;y:232px;width:root.menu-width - 46px;height:1px;background:#ffffff36;}
     for tag[i] in ["时间","字号"]:Rectangle{
       visible:root.can-read;x:17px;y:238px + i*47px;width:root.menu-width - 34px;height:42px;
       T{x:8px;text:tag;font-weight:600;color:white;}
       Btn{x:58px;width:40px;text:"−";plain:true;white:true;fire=>{root.action(i==0 ? "delay" : "zoom",i==0 ? -100 : -1);}}
       Btn{x:99px;width:90px;text:i==0 ? root.delay : (100 + root.zoom*8)+"%";plain:true;white:true;fire=>{root.action(i==0 ? "delay" : "zoom",0);}}
       Btn{x:190px;width:40px;icon:"plus";white:true;fire=>{root.action(i==0 ? "delay" : "zoom",i==0 ? 100 : 1);}}
     }
    }
   }
 }
 }

 if root.panel && root.page!=2:TouchArea{clicked=>{root.panel=false;}}
 queue-card:=Rectangle{
 property<bool> night:root.page==2;
 x:root.panel ? root.q-left : root.page==2 ? root.q-left + 50px : root.width + 30px;
 opacity:root.panel ? 1 : 0;
 visible:!root.sampling && self.opacity>0.001;
 animate opacity{duration:root.still ? 0ms : 210ms;easing:ease-out;}
 y:root.q-top;width:root.q-width;height:root.q-height;
 animate x{duration:root.still ? 0ms : 320ms;easing:cubic-bezier(0.19,0.86,0.22,1);}
 background:self.night ? #292735fa : #fafafcfa;border-radius:26px;border-color:self.night ? #ffffff42 : #dddde2;border-width:1px;
 drop-shadow-blur:24px;drop-shadow-color:#00000025;drop-shadow-offset-y:6px;
 if root.queue-glass.width>0:Rectangle{border-radius:26px;clip:true;
  Image{source:root.queue-glass;width:100%;height:100%;image-fit:fill;}
  if queue-card.night:Rectangle{border-radius:26px;border-color:#ffffff30;border-width:1px;background:@linear-gradient(160deg,#ffffff22,#17161c44 45%,#14141a79);}
  if !queue-card.night:Rectangle{border-radius:26px;border-color:#ffffffb4;border-width:1px;background:@linear-gradient(160deg,#ffffff0a,#f6f8ff46 45%,#ffffff40);}
 }
 TouchArea{}
 T{x:21px;y:14px;height:36px;text:"播放队列";font-size:20px;font-weight:700;color:queue-card.night ? white : #202023;}
 Btn{x:parent.width - 152px;y:16px;text:"管理队列";plain:true;white:queue-card.night;fire=>{root.panel=false;root.named("list","播放队列");}}
 Btn{x:parent.width - 50px;y:16px;icon:"close";white:queue-card.night;fire=>{root.panel=false;}}
 T{x:22px;y:51px;width:295px;height:22px;text:root.queue-count==0 ? "播放歌曲后会显示在这里" : (root.playing ? "正在播放" : "已暂停")+"   ·   "+(root.cursor+1)+" / "+root.queue-count;color:queue-card.night ? #ffffffaa : #727277;font-size:13px;}
 queue-scroll:=ScrollView{x:12px;y:86px;width:parent.width - 24px;height:parent.height - 104px;horizontal-scrollbar-policy:always-off;content-height:root.queue-count*58px;
 scrolled=>{root.queue-window();}
 for entry[i] in root.upcoming:Rectangle{
 property<int> pos:root.queue-first + i;
 property<bool> current:self.pos==root.cursor;
 x:0;y:self.pos*58px;width:root.q-width - 40px;height:55px;border-radius:13px;
 background:self.current ? (queue-card.night ? #ffffff29 : #ff234516) : q.has-hover ? (queue-card.night ? #ffffff12 : #00000009) : transparent;
 animate background{duration:140ms;}
 Art{x:8px;width:39px;height:39px;pic:entry.art;border-radius:6px;}
 T{x:58px;y:6px;width:parent.width - 87px;height:23px;text:entry.name;font-weight:600;color:queue-card.night ? white : #1e1e20;}
 T{x:58px;y:28px;width:parent.width - 86px;height:20px;text:entry.sub;font-size:12px;color:queue-card.night ? #ffffffac : #77777b;}
 if self.current || q.has-hover:Icon{x:parent.width - 28px;width:15px;height:15px;name:parent.current && root.playing && !q.has-hover ? "vol" : "play";ink:queue-card.night ? white : #eb3154;}
 q:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("queued",parent.pos);}}}
 }
 }
 Rectangle{visible:root.page!=4 && root.page!=2 && !root.sampling;x:root.dock-x;y:root.dock-y;width:root.dock-w;height:72px;border-radius:36px;background:#f7f7f9;drop-shadow-blur:20px;drop-shadow-color:#00000036;drop-shadow-offset-y:5px;
 Rectangle{border-radius:36px;clip:true;
 Image{source:root.glass;width:100%;height:100%;image-fit:fill;}
 Rectangle{border-radius:36px;border-color:#ffffffda;border-width:1px;}
 Rectangle{width:128px;height:3px;y:1px;x:clamp(shine.mouse-x - 64px,32px,parent.width - 160px);background:@linear-gradient(90deg,#fff0,#fff,#fff0);opacity:shine.has-hover ? 1 : 0;animate opacity{duration:180ms;}}
 shine:=TouchArea{}
 Btn{x:12px;icon:"shuffle";muted:root.mode!="随机播放";plain:root.mode=="随机播放";fire=>{root.action("shuffle",0);}}
 Btn{x:48px;icon:"prev";sz:20px;fire=>{root.action("next",-1);}}
 Btn{x:85px;icon:root.playing ? "pause" : "play";sz:25px;fire=>{root.action("toggle",0);keys.focus();}}
 Btn{x:122px;icon:"next";sz:20px;fire=>{root.action("next",1);}}
 Btn{x:158px;icon:"repeat";muted:root.mode!="单曲循环";plain:root.mode=="单曲循环";fire=>{root.action("repeat",0);}}
 Rectangle{x:201px;y:9px;width:parent.width - 449px;height:54px;border-radius:7px;clip:true;
 Art{x:0;y:0;width:54px;height:54px;pic:root.cover;opacity:root.lift-cover || root.retreat>0.001 ? 0 : 1;}
 T{x:64px;y:4px;height:21px;width:parent.width - 102px;text:root.actual;font-size:13px;font-weight:700;horizontal-alignment:center;}
 T{x:64px;y:24px;height:17px;width:parent.width - 102px;text:root.actual-sub;color:#727277;font-size:11px;horizontal-alignment:center;}
 TouchArea{x:0;y:0;width:parent.width - 32px;height:40px;mouse-cursor:pointer;clicked=>{root.action("listen",0);}}
 Btn{x:parent.width - 33px;y:5px;icon:"heart";plain:root.now-fav;muted:!root.now-fav;sz:16px;fire=>{root.action("like-now",0);}}
 Bar{x:62px;y:38px;width:parent.width - 74px;ratio:root.position;ink:#e62b4d;seek(v)=>{root.action("seek",round(v*1000));}}
 }
 Btn{x:parent.width - 242px;icon:"vol";sz:16px;muted:true;fire=>{root.action("mute",0);}}
 Bar{x:parent.width - 207px;width:80px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 Btn{x:parent.width - 114px;icon:"lyrics";plain:root.page==2;fire=>{root.action("listen",0);}}
 Btn{x:parent.width - 79px;icon:"queue";plain:root.panel;fire=>{root.action("panel",0);}}
 Btn{x:parent.width - 44px;icon:"mini";fire=>{root.action("page",4);}}
 }
 }
if page==4:Rectangle{
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;}
 Rectangle{background:#ffffffca;}
 Art{x:16px;width:98px;height:98px;pic:root.cover;}
 T{x:130px;y:12px;height:25px;width:parent.width - 178px;text:root.actual;font-size:16px;font-weight:700;}
 T{x:130px;y:39px;height:21px;width:parent.width - 179px;text:root.actual-sub;color:#858589;}
 Bar{x:130px;y:64px;width:parent.width - 158px;ratio:root.position;seek(v)=>{root.action("seek",round(v*1000));}}
 Btn{x:parent.width - 44px;y:10px;icon:"mini";fire=>{root.action("restore",0);}}
 for k[i] in ["prev",root.playing ? "pause" : "play","next"]:Btn{x:128px + i*45px;y:parent.height - 45px;icon:k;fire=>{root.action(i==1 ? "toggle" : "next",i - 1);}}
 Bar{x:parent.width - 140px;y:parent.height - 36px;width:106px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 }
 if root.page!=2 && root.retreat>0.001 && !root.sampling:Rectangle{
  Image{source:root.return-view;width:100%;height:100%;image-fit:fill;opacity:root.retreat;}
  if root.return-cover.width>0:Art{
   pic:root.return-cover;
   x:root.width*root.return-x*root.retreat + (root.dock-x + 228px)*(1 - root.retreat) - self.width/2;
   y:root.artwork-y*root.retreat + (root.dock-y + 36px)*(1 - root.retreat) - self.height/2;
   width:root.height*root.return-size*root.retreat + 54px*(1 - root.retreat);height:self.width;
   border-radius:7px + root.retreat*(root.deck-w*0.026 - 7px);
  }
 }
 if root.status!="":Rectangle{x:root.side + 15px;y:parent.height - 146px;width:parent.width - root.side - 30px;height:40px;background:#313135;border-radius:7px;
 T{x:12px;width:parent.width - 54px;color:white;text:root.status;}
 Btn{x:parent.width - 38px;icon:"close";white:true;fire=>{root.action("clear",0);}}}
 if root.create:Rectangle{opacity:root.modal;background:#00000035;TouchArea{clicked=>{root.create=false;}}
 Rectangle{width:408px;height:190px;y:(parent.height - self.height)/2 + (1 - root.modal)*22px;background:white;border-radius:14px;TouchArea{}
 T{x:24px;y:19px;width:330px;height:32px;font-size:19px;font-weight:700;text:"新建播放列表";}
 Field{x:24px;y:70px;width:360px;hint:"播放列表名称";text <=> root.target;accepted=>{root.named("create",root.target);root.create=false;keys.focus();}}
 Btn{x:192px;y:133px;text:"取消";fire=>{root.create=false;}}
 Btn{x:292px;y:133px;text:"创建";red:true;fire=>{root.named("create",root.target);root.create=false;keys.focus();}}
 }}
 if root.drawer:Rectangle{opacity:root.modal;background:#00000035;TouchArea{clicked=>{root.drawer=false;}}
 Rectangle{width:440px;height:472px;y:(parent.height - self.height)/2 + (1 - root.modal)*22px;background:white;border-radius:14px;TouchArea{}
 T{x:25px;y:19px;height:34px;text:"播放列表";font-size:21px;font-weight:700;}
 Btn{x:390px;y:19px;icon:"close";fire=>{root.drawer=false;}}
 T{x:25px;y:65px;width:388px;height:22px;text:"当前选择   "+root.current;color:#77777c;}
 Field{x:25px;y:103px;width:390px;hint:"输入新建或已有的播放列表名称";text <=> root.target;}
 for k[i] in ["加入所选歌曲","批量加入","保存筛选","重命名","上移","下移","移出列表",root.confirm-delete ? "确定删除" : "删除列表","下一首播放","加入待播","导入","导出"]:Btn{
 x:25px + mod(i,2)*200px;y:158px + floor(i/2)*44px;width:190px;text:k;red:i==0 || (root.confirm-delete&&i==7);
 fire=>{if i==7&&!root.confirm-delete{root.confirm-delete=true;}else{root.confirm-delete=false;if i==9{root.action("add",0);}else{root.named(["save","batch","smart","rename","up","down",root.group=="播放队列" ? "unqueue" : "remove","delete","insert","","import","export"][i],i==6 ? root.group : root.target);}root.drawer=false;keys.focus();}}}
 Btn{x:25px;y:427px;width:185px;text:"添加音乐文件夹";plain:true;fire=>{root.drawer=false;root.action("folder",0);}}
 Btn{x:228px;y:427px;width:180px;text:"重新扫描";plain:true;fire=>{root.drawer=false;root.action("scan",0);}}
 }}
}
}
