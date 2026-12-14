slint::slint! {
#[edition = "1.19"]
import { WindowLights, TitleStrip } from "window.slint";
import { ScrollView, AboutSlint } from "std-widgets.slint";
export struct VerseImage {pic:image,left:float,top:float,span:float,extent:float}
export struct Widget {key:string,title:string,badge:string}
export struct FieldValue {label:string,value:string}
export struct Addon {id:string,name:string,summary:string,detail:string,icon:string,installed:bool,active:bool,enabled:bool,repair:bool,network:bool,bad:bool}
export struct Access {host:string,allowed:bool}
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
 name=="plugin" ? @image-url("icons/plugin.svg") :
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
 border-radius:22px;backdrop-blur:9px;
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
 title:"Side B Studio";icon:@image-url("icons/app.svg");preferred-width:1180px;preferred-height:758px;
 min-width:page==4 ? 520px : 930px;min-height:page==4 ? 138px : 610px;background:#fff;
 in property<bool> custom-frame:true;
 in property<bool> direct-drag;
 callback drag-window();
 in property<bool> window-focused:true;
 no-frame:root.custom-frame;
 resize-border-width:root.custom-frame && !root.full-screen && !root.maximized ? 6px : 0px;
 property<bool> chrome:root.custom-frame && !root.full-screen;
 function zoom-window() { if root.page==4 {root.action("restore",0);} else if !root.full-screen {root.maximized=!root.maximized;} }
 in property<float> probe-scroll;
 property<float> scroll-test:root.probe-scroll;
 animate scroll-test{duration:1320ms;easing:ease-in-out;}
 in property<[Row]> songs;
 in property<[Tile]> albums;
 in property<[int]> picks;
 in property<[string]> lists;
 in property<[Widget]> widgets-side;
 in property<bool> widgets-settings;
 in property<bool> widgets-track;
 in property<bool> widgets-player;
 in-out property<string> widget-key;
 in property<string> widget-target;
 in property<string> widget-title;
 in property<string> widget-summary;
 in property<[FieldValue]> widget-rows;
 in property<[Widget]> widget-choices;
 in property<[string]> widget-actions;
 callback widget(string,string);
 callback choose-widget(int);
 in property<[Addon]> addons;
 in property<bool> installing;
 in property<[Access]> domains;
 in property<string> permission-title;
 in property<string> permission-text;
 in-out property<string> inspector;
 in-out property<string> removing;
 callback manage(string,string,string);
 in property<int> display-hz;
 in property<bool> can-read;
 in property<bool> matching;
 in property<string> sheet-note;
 in property<string> lyric-directory;
 in property<bool> can-script;
 in property<bool> can-effect;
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
 in property<int> browser:12;
 changed browser=>{gridview.content-y=0px;tableview.content-y=0px;}
 changed chunk=>{gridview.content-y=0px;tableview.content-y=0px;}
 // The backdrop finishes before the cover, avoiding a full rebuild
 // of the library beneath an almost opaque surface on high-DPI displays.
 property<float> blend: min(1,root.expansion*1.15);
 property<bool> underlay:root.page!=4 && root.blend<1;
 in property<image> ambient;
 in property<bool> cover-pending;
 in-out property<bool> panel;
 in property<[Tile]> upcoming;
 in property<int> queue-first;
 in property<int> queue-count;
 in-out property<length> queue-y <=> queue-scroll.content-y;
 callback queue-window();
 property<length> q-width:root.page==2 ? clamp(336px,root.width*0.392,580px) : 336px;
 property<length> q-left:root.page==2 ? root.width*0.5 + (root.text-w - root.q-width)/2 : root.width - 354px;
 property<length> q-top:root.page==2 ? max(26px,root.height*0.0875) : 16px;
 property<length> q-height:root.page==2 ? root.height - root.q-top - max(84px,root.q-top) : root.height - 112px;
 out property<float> queue-height:root.q-height/1px;
 in property<int> cursor;
 in property<image> field;
 in property<image> large-art;
 in property<image> outgoing;
 in property<bool> changing;
 in property<float> duration-s;
 out property<float> expansion:root.page==2 ? 1 : 0;
 animate expansion {duration:root.still ? 0ms : root.page==2 ? 420ms : 380ms;easing:cubic-bezier(0.21,0.78,0.22,1);}
 out property<float> dissolve:root.changing ? 0 : 1;
 animate dissolve {duration:root.changing || root.still ? 0ms : 360ms;easing:ease-out;}
 property<bool> controls:true;
 property<bool> darken:root.page==2 && !root.controls;
 Timer{running:root.page==2 && root.controls;interval:2800ms;triggered=>{root.controls=false;}}

 in property<[VerseImage]> verses;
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
 callback reader(string,float);
 function toggle-words(){
   if root.panel{root.panel=false;root.show-words=true;}
   else if root.has-lyrics{root.show-words=!root.show-words;}
   else if root.can-read{root.action("attach",0);}
 }
 changed show-words=>{root.reader("reset",0);}
 property<length> deck-w:min(self.width*0.37,self.height*0.42);
 property<length> center-x:(root.has-lyrics && root.show-words) || root.panel ? root.width*0.25 : root.width*0.5;
 property<length> artwork-y:root.height*0.38;
 property<length> meta-y:root.height*0.634;
 property<length> text-w:min(self.width*0.4375,self.height*0.84);
 out property<float> column-width:text-w/1px;
 out property<float> song-size:clamp(29px,min(self.width*0.038,self.height*0.054),76px)/1px;
 property<length> menu-width:274px;
 property<length> menu-height:(root.can-read ? 422px : 155px) + (root.widgets-player ? 46px : 0px);
 property<length> menu-x:root.center-x + root.deck-w/2 - 34px;
 property<length> menu-y:min(root.meta-y + 9px,root.height - root.menu-height - 24px);
 animate center-x{duration:root.still ? 0ms : 490ms;easing:cubic-bezier(0.2,0.82,0.16,1);}
 property<float> show-sheet:root.song-menu ? 1 : 0;
 animate show-sheet{duration:root.still ? 0ms : 250ms;easing:cubic-bezier(0.18,0.9,0.28,1);}

 in property<bool> still;
 in property<int> flow;
 property<length> dock-w:min(846px,root.width - root.side - 38px);
 property<length> dock-x:root.side + (root.width - root.side - dock-w)/2;
 property<length> dock-y:root.height - 94px;
 callback refract();
 changed width=>{root.refract();}
 changed height=>{root.refract();}
 changed panel=>{if root.panel{root.song-menu=false;root.volume-menu=false;}else{root.queue-window();}}
 property<float> modal:root.drawer || root.create ? 1 : 0;
 animate modal{duration:root.still ? 0ms : 180ms;easing:ease-out;}
 property<int> turn:0;
 property<float> turn-position:root.turn;
 animate turn-position {duration:root.still ? 0ms : 280ms;easing:ease-out;}
 property<float> reveal:1 - clamp(root.turn - root.turn-position,0,1);
 changed page=>{root.controls=true;root.panel=false;root.song-menu=false;root.volume-menu=false;if !root.still && root.page!=2 && root.expansion<0.001{root.turn+=1;}}



 in-out property<string> target;
 in-out property<string> query;
 in-out property<bool> drawer;
 in-out property<bool> create;
 in property<string> detail-by;
 in-out property<bool> confirm-delete;
 property<length> side:page==4 ? 0px : clamp(self.width*0.19,197px,238px);
 out property<int> columns:max(3,round((self.width - self.side - 42px)/185px));
 property<length> w:floor((self.width - self.side - 62px - (columns - 1)*20px - 12px)/columns / 1px)*1px;
 property<bool> grid:browser==0 || browser==9 || browser==10;
 property<bool> table:browser==1 || browser==11;
 callback action(string,int);
 callback named(string,string);
 forward-focus:keys;
 keys:=FocusScope {key-pressed(e)=>{
 if root.widget-key!=""{if e.text==Key.Escape{root.widget-key="";}return accept;}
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
 if e.text==Key.Escape{if root.inspector!=""{root.inspector="";}else if root.panel{root.panel=false;}else if root.create{root.create=false;}else if root.drawer{root.drawer=false;}else{root.action("back",0);}return accept;}
 if e.text==Key.RightArrow{root.action("next",1);return accept;}
 if e.text==Key.LeftArrow{root.action("next",-1);return accept;}
 return reject;}}
 Rectangle{visible:root.underlay;x:0;y:0;width:root.side;height:100%;background:#f4f4f6;
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;opacity:0.085;}
 Rectangle{x:parent.width - 1px;width:1px;background:#dedee0;}
 Image{x:root.chrome ? root.side - 97px : 21px;y:root.chrome ? 19px : 21px;width:root.chrome ? 22px : 29px;height:self.width;source:@image-url("icons/app.svg");}
 T{x:root.chrome ? root.side - 68px : 59px;y:root.chrome ? 12px : 17px;height:36px;text:"Side B";font-weight:800;font-size:root.chrome ? 17px : 22px;letter-spacing:-0.6px;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;height:55px;width:parent.width - 6px;zoom=>{root.zoom-window();}}
 Field{x:15px;y:69px;width:parent.width - 30px;search:true;hint:"搜索";focused=>{if root.query==""{root.action("nav",8);}}text <=> root.query;edited(s)=>{root.named("search",s);}accepted=>{root.action("enter",0);keys.focus();}}
 Nav{x:11px;y:111px;width:parent.width - 24px;title:"主页";active:root.browser==12;icon:"grid";fire=>{keys.focus();root.action("nav",7);}}
 ScrollView{x:8px;y:158px;width:parent.width - 16px;height:parent.height - 219px;content-height:403px + max(0,root.lists.length - 7)*37px + (root.widgets-side.length>0 ? 41px + root.widgets-side.length*37px : 0px);horizontal-scrollbar-policy:always-off;
 T{x:14px;y:3px;height:25px;text:"资料库";font-size:12px;font-weight:700;color:#808086;}
 for item[i] in ["最近添加","艺人","专辑","歌曲","喜欢的歌曲","最近播放","常听歌曲"]:Nav{
 x:3px;y:32px + i*37px;width:root.side - 27px;title:item;icon:["time","artist","album","music","heart","list","star"][i];
 active:i==0 ? root.browser==0 : i==1 ? root.browser==10 : i==2 ? root.browser==9 : root.browser==1 && root.group==["","","","全部歌曲","我喜欢的","最近播放","常听歌曲"][i];
 fire=>{keys.focus();root.action("nav",i);}
 }
 Rectangle{x:14px;y:306px;height:1px;width:root.side - 48px;background:#dfdfe2;}
 T{x:14px;y:319px;height:30px;text:"播放列表";font-size:12px;font-weight:700;color:#808086;}
 Btn{x:root.side - 60px;y:318px;icon:"plus";plain:true;fire=>{root.create=true;root.target="";root.confirm-delete=false;}}
 for name[i] in root.lists:Rectangle{x:3px;y:356px + (i - 6)*37px;width:root.side - 27px;height:36px;visible:i>=6;
 Nav{width:100%;title:name;icon:"list";active:root.browser==1 && root.group==name;fire=>{keys.focus();root.named("list",name);}}}
 if root.widgets-side.length>0:Rectangle{x:0;y:401px + max(0,root.lists.length - 7)*37px;width:root.side - 24px;height:34px+root.widgets-side.length*37px;
  T{x:14px;y:0;height:25px;text:"扩展";font-size:12px;font-weight:700;color:#808086;}
  for side-widget[i] in root.widgets-side:Rectangle{x:3px;y:30px + i*37px;width:root.side - 27px;height:36px;
   Nav{width:100%;title:side-widget.title;icon:"plugin";fire=>{keys.focus();root.widget("sidebar",side-widget.key);}}
   if side-widget.badge!="":Rectangle{x:parent.width - 64px;width:60px;height:22px;border-radius:11px;background:#e6e6eb;
    T{font-size:11px;font-weight:600;text:side-widget.badge;color:#696970;horizontal-alignment:center;}
   }
  }
 }
 if root.lists.length<=6:Btn{x:8px;y:354px;width:148px;text:"新建播放列表";icon:"plus";plain:true;fire=>{root.create=true;root.target="";}}
 }
 Rectangle{x:17px;y:parent.height - 58px;height:1px;width:parent.width - 34px;background:#dedee2;}
 Nav{x:11px;y:parent.height - 47px;width:parent.width - 23px;title:"设置";icon:"settings";active:root.browser==15 || root.browser==3 || (root.browser>=5 && root.browser<=8);fire=>{root.action("page",3);}}
 }
 Rectangle{visible:root.underlay;cache-rendering-hint:root.expansion>0 && root.underlay;x:root.side + 31px;y:24px + (1 - root.reveal)*15px;width:parent.width - root.side - 62px;height:parent.height - (root.grid || root.table || root.browser==12 ? 30px : 115px);
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x: -31px;y: -18px;height:57px;width:parent.width + 56px;zoom=>{root.zoom-window();}}
 if root.browser==13:Rectangle{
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
 if root.browser==12:Rectangle{
 home:=Rectangle{
 property<int> cols:clamp(floor(parent.width/208px),3,6);
 property<length> tile:(parent.width - 14px - (cols - 1)*18px)/cols;
 property<length> tall:tile*1.18;
 T{x:0;y:0;height:50px;text:"主页";font-size:31px;font-weight:800;}
 if root.albums.length>0:Btn{x:parent.width - 126px;y:8px;width:122px;text:"随机播放";icon:"shuffle";plain:true;fire=>{root.action("random",0);}}
 if root.albums.length==0:Rectangle{
  y:54px;height:parent.height - 145px;
  Rectangle{width:88px;height:88px;y:parent.height*0.37 - 58px;border-radius:22px;background:@linear-gradient(145deg,#ff6981,#ec214a 60%,#d81842);drop-shadow-color:#ec244832;drop-shadow-blur:23px;drop-shadow-offset-y:7px;
   Icon{name:"music";width:46px;height:46px;ink:white;}
  }
  T{height:38px;y:parent.height*0.37 + 47px;text:"把喜欢的音乐放在一起";font-size:24px;font-weight:750;horizontal-alignment:center;}
  T{height:28px;y:parent.height*0.37 + 88px;text:"选择本地文件夹，自动整理歌曲、专辑和艺人。";color:#73737b;horizontal-alignment:center;}
  Rectangle{width:300px;height:40px;y:parent.height*0.37 + 136px;
   Btn{x:0;width:165px;height:36px;border-radius:18px;text:"添加音乐文件夹";icon:"plus";red:true;fire=>{root.action("folder",0);}}
   Btn{x:174px;width:126px;height:36px;border-radius:18px;text:"管理插件";icon:"plugin";fire=>{root.action("page",15);}}
  }
 }
 if root.albums.length>0:ScrollView{
 x:0;y:58px;width:100%;height:parent.height - 58px;horizontal-scrollbar-policy:always-off;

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

 Rectangle{visible:root.grid || root.table;height:parent.height - (root.chunks>1 ? 94px : 0px);y:0;
 property<length> offset:root.browser==11 ? 106px : 0px;
 if root.browser==11:Art{x:0;y:1px;width:163px;height:163px;pic:root.hero;}
 if root.browser==11:T{x:185px;y:58px;height:24px;width:parent.width - 200px;color:#ec264b;font-size:17px;text:root.detail-by;}
 if root.browser==11:Btn{x:parent.width - 94px;y:4px;icon:"back";text:"返回";plain:true;fire=>{root.action("back",0);}}
 T{x:root.browser==11 ? 185px : 0px;y:root.browser==11 ? 11px : 0px;height:46px;width:parent.width - 286px;text:root.heading;font-size:28px;font-weight:800;letter-spacing:-0.7px;}
 T{x:root.browser==11 ? 186px : 1px;y:root.browser==11 ? 87px : 46px;height:21px;width:parent.width - 280px;text:root.subtitle;font-size:13px;color:#85858c;}
 Btn{x:root.browser==11 ? 185px : parent.width - 250px;y:root.browser==11 ? 129px : 13px;width:101px;text:"播放全部";icon:"play";sz:13px;red:true;fire=>{root.action("all",0);}}
 Btn{x:root.browser==11 ? 295px : parent.width - 140px;y:root.browser==11 ? 129px : 13px;width:101px;text:"随机播放";icon:"shuffle";sz:15px;fire=>{root.action("random",0);}}
 Btn{x:root.browser==11 ? 403px : parent.width - 32px;y:root.browser==11 ? 129px : 13px;icon:"more";plain:true;fire=>{root.drawer=true;root.confirm-delete=false;}}
 Rectangle{x:0;y:80px + parent.offset;width:100%;height:1px;background:#e7e7ea;}
 if root.chunks>1:Rectangle{x:0;y:parent.height - 36px;height:34px;width:100%;
 Btn{x:parent.width/2 - 160px;text:"上一页";plain:true;fire=>{root.action("chunk",-1);}}
 T{x:parent.width/2 - 59px;width:118px;text:(root.chunk+1)+"  /  "+root.chunks;horizontal-alignment:center;}
 Btn{x:parent.width/2 + 68px;text:"下一页";plain:true;fire=>{root.action("chunk",1);}}}
 Rectangle{visible:root.grid;x:0;y:101px;width:parent.width;height:parent.height - (root.chunks>1 ? 142px : 101px);
 gridview:=ScrollView{x:0;y:0;height:100%;width:100%;horizontal-scrollbar-policy:always-off;content-height:102px + ceil(root.albums.length/root.columns)*(root.w + 73px);
 for a[i] in root.albums:Rectangle{
 x:mod(i,root.columns)*(root.w + 20px);y:floor(i/root.columns)*(root.w + 73px);
 width:root.w;height:self.width + 64px;
 Art{x:0;y:0;width:parent.width;height:parent.width;pic:a.art;round:root.browser==10;}
 T{x:1px;y:parent.width + 7px;width:parent.width - 2px;height:20px;text:a.name;font-weight:600;font-size:14px;horizontal-alignment:root.browser==10 ? center : left;}
 T{x:1px;y:parent.width + 28px;width:parent.width - 2px;height:18px;text:a.sub;color:#848489;font-size:13px;horizontal-alignment:root.browser==10 ? center : left;}
 card:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("album",i);}}
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:160ms;}x:0;y:0;width:parent.width;height:parent.width;border-radius:root.browser==10 ? self.width/2 : 7px;background:#0000002b;}
 playhit:=TouchArea{x:parent.width - 50px;y:parent.width - 50px;width:42px;height:42px;mouse-cursor:pointer;
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:180ms;}width:36px;height:36px;border-radius:18px;background:#fffffff0;Icon{name:"play";ink:#ec264b;}}
 clicked=>{root.action("tile-play",i);}}
 }
 }
 }

 Rectangle{visible:root.table;x:0;y:82px + parent.offset;width:100%;height:parent.height - parent.offset - (root.chunks>1 ? 120px : 82px);
 for k[i] in ["歌曲","艺人","专辑","时长"]:T{x:[56px,parent.width * 0.39,parent.width * 0.60,parent.width - 115px][i];y:0;height:36px;width:110px;font-size:12px;font-weight:600;color:#737378;text:k;}
 tableview:=ScrollView{property<float> last:root.scroll-test;changed last=>{self.content-y=-max(0px,self.content-height - self.height)*self.last;}x:0;y:38px;height:parent.height - 38px;width:100%;content-height:102px + root.songs.length*53px;horizontal-scrollbar-policy:always-off;
 for song[i] in root.songs:Rectangle{x:0;y:i*53px;width:root.width - root.side - 76px;height:53px;
 // Keep the three nearest rows at either end for smooth scrolling.
 // Off-screen artwork and text need no widgets until they approach the viewport.
 if self.y + tableview.content-y > -212px && self.y + tableview.content-y < tableview.height + 159px:Rectangle{border-radius:6px;background:song.selected ? #fce6ea : hit.has-hover ? #f0f0f3 : mod(i,2)==0 ? #f8f8fa : #fff;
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
 }
 if (root.table && root.songs.length==0) || (root.grid && root.albums.length==0):Rectangle{x:0;y:108px;width:100%;height:parent.height - 110px;background:white;
 Icon{y:parent.height/2 - 96px;width:52px;height:52px;ink:#bbbcc1;name:"music";}
 T{y:parent.height/2 - 30px;height:28px;text:root.query!="" ? "没有符合条件的歌曲" : "这里还没有音乐";horizontal-alignment:center;font-size:18px;font-weight:700;}
 Btn{y:parent.height/2 + 16px;text:"添加音乐文件夹";width:150px;red:true;fire=>{root.action("folder",0);}}
 }
 }
 if root.browser==15 || root.browser==3 || (root.browser>=5 && root.browser<=8):Rectangle{
 T{x:0;y:0;height:48px;text:"设置";font-size:28px;font-weight:800;}
 if root.widgets-settings:Btn{x:parent.width - 124px;y:7px;width:122px;plain:true;icon:"plugin";text:"界面扩展";fire=>{root.widget("settings","");}}
 for k[i] in ["均衡器","音频输出","插件","脚本","VST3","关于"]:Btn{visible:(i!=3 || root.can-script) && (i!=4 || root.can-effect);x:(i - (i>3 && !root.can-script ? 1 : 0) - (i>4 && !root.can-effect ? 1 : 0))*102px;y:62px;text:k;red:[3,8,15,6,7,5][i]==root.browser;fire=>{root.action("page",[3,8,15,6,7,5][i]);}}
 Rectangle{x:0;y:110px;height:1px;background:#e1e1e4;}
 if root.browser==15:Rectangle{x:0;y:120px;height:parent.height - 120px;
 T{x:0;y:0;width:parent.width - 192px;height:30px;text:"按需添加功能";font-size:19px;font-weight:700;}
 if root.can-read:Btn{x:150px;y:0;width:130px;text:"选择歌词目录";plain:true;icon:"lyrics";fire=>{root.action("lyric-dir",0);}}
 if root.can-read && root.lyric-directory!="":Btn{x:281px;y:0;width:84px;plain:true;text:"清除目录";fire=>{root.action("clear-lyrics-dir",0);}}
 T{x:0;y:32px;width:parent.width - 200px;height:20px;text:root.can-read && root.lyric-directory!="" ? "自动读取 · " + root.lyric-directory : "扩展默认离线。安装外部插件后，需手动启用。";font-size:13px;color:#74747c;}
 Btn{x:parent.width - 182px;y:8px;width:34px;icon:"repeat";plain:true;fire=>{root.manage("browse","","");}}
 Btn{x:parent.width - 141px;y:8px;width:141px;icon:"plus";red:true;text:root.installing ? "处理中…" : "从文件安装";fire=>{root.manage("install","","");}}
 if root.addons.length==0 && !root.installing:Rectangle{y:68px;height:parent.height - 72px;
  Rectangle{width:64px;height:64px;y:parent.height*0.31 - 32px;border-radius:18px;background:#f7f0f3;Icon{name:"plugin";ink:#ed3154;width:33px;height:33px;}}
  T{height:28px;y:parent.height*0.31 + 48px;text:"还没有插件";font-size:18px;font-weight:700;horizontal-alignment:center;}
  T{height:28px;y:parent.height*0.31 + 80px;text:"选择 .sbp 文件，或将插件包放到应用旁的 Plugins 文件夹再刷新。";color:#707079;horizontal-alignment:center;}
 }
 ScrollView{x:0;y:64px;width:100%;height:parent.height - 64px;horizontal-scrollbar-policy:always-off;content-height:root.addons.length*97px + 15px;
  for ext[i] in root.addons:Rectangle{x:0;y:i*97px;width:root.width - root.side - 80px;height:96px;
   Rectangle{x:0;y:22px;width:49px;height:49px;border-radius:13px;background:ext.active ? #ec3453 : #f2f2f6;
     Icon{width:24px;height:24px;name:ext.icon;ink:ext.active ? #ffffff : #76767f;}
   }
   T{x:65px;y:9px;height:23px;width:parent.width - 325px;text:ext.name;font-size:16px;font-weight:700;}
   T{x:65px;y:34px;height:21px;width:parent.width - 325px;text:ext.detail;font-size:12px;color:ext.active ? #bf203e : #7c7c83;}
   T{x:65px;y:59px;height:24px;width:parent.width - 72px;text:ext.summary;font-size:13px;color:ext.bad ? #b96121 : #62626a;}
   if ext.network:Btn{x:parent.width - 246px;y:17px;width:84px;text:"联网权限";plain:true;fire=>{root.manage("access",ext.id,"");}}
   if ext.installed:Btn{x:parent.width - 161px;y:17px;width:75px;plain:true;text:root.removing==ext.id ? "确认移除" : "移除";fire=>{if root.removing==ext.id{root.manage("remove",ext.id,"");}else{root.removing=ext.id;}}}
   Btn{x:parent.width - (ext.installed ? 85px : 114px);y:17px;width:ext.installed ? 82px : 111px;
     text:ext.repair ? "重新安装" : !ext.installed ? "安装并启用" : ext.enabled ? "停用" : "启用";
     red:ext.installed && !ext.enabled;
     fire=>{root.manage(!ext.installed || ext.repair ? "get" : ext.enabled ? "off" : "on",ext.id,"");}
   }
   Rectangle{x:65px;y:parent.height - 1px;width:parent.width - 65px;height:1px;background:#e5e5e9;}
  }
 }
 }
 if root.browser==3:Rectangle{x:0;y:128px;width:100%;height:parent.height - 150px;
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
 if root.browser==5:Rectangle{x:0;y:136px;width:100%;height:parent.height - 140px;
 T{x:0;y:0;height:36px;text:"Side B Studio   0.6.1";font-size:22px;font-weight:700;}
 T{x:0;y:45px;width:100%;height:98px;text:"本地资料库 · 独立播放器" + (root.display-hz>0 ? "   ·   跟随屏幕 " + root.display-hz + " Hz" : "") + "\n空格键播放或暂停，左右方向键切歌\n搜索支持 artist:、album:、ext:、plays>=、sec>=，用 & 和 | 组合条件。";}
 Btn{x:0;y:163px;width:136px;text:"添加音乐文件夹";fire=>{root.action("folder",0);}}
 Btn{x:148px;y:163px;text:"重新扫描";fire=>{root.action("scan",0);}}
 Btn{x:250px;y:163px;text:"退出";fire=>{root.action("quit",0);}}
 AboutSlint{x:0;y:220px;width:300px;height:110px;}
 }
 if root.browser>=6 && root.browser<=8:Rectangle{x:0;y:129px;width:100%;height:parent.height - 145px;
 T{x:0;y:0;width:100%;height:52px;wrap:word-wrap;text:root.browser==6 ? "单击运行隔离脚本。仅提供所选歌曲信息及均衡器参数，默认禁网。" : root.browser==7 ? "使用 effects 文件夹中的立体声 VST3 效果器。下次播放生效。" : "选择下次播放使用的输出设备。点击速度值恢复原速。";}
 if root.browser!=6:Btn{x:0;y:59px;width:180px;text:root.browser==8 ? "系统默认输出" : "关闭效果器";red:root.browser==8 ? root.device=="" : root.chosen=="";fire=>{root.named(root.browser==8 ? "device" : "effect","");}}
 property<[string]> items:root.browser==6 ? root.scripts : root.browser==7 ? root.effects : root.devices;
 ScrollView{x:0;y:103px;height:parent.height - 161px;width:100%;content-height:parent.items.length * 44px;
 for v[i] in parent.items:Btn{x:0;y:i*44px;width:560px;text:v;red:root.browser==8 ? root.device==v : root.chosen==v;fire=>{root.named(root.browser==8 ? "device" : root.browser==6 ? "script" : "effect",v);}}}
 if root.browser==8:HorizontalLayout{x:0;y:parent.height - 44px;height:32px;width:316px;spacing:8px;for v[i] in ["减速",root.speed,"加速"]:Btn{text:v;fire=>{root.action("speed",i - 1);}}}
 }
 }
 }
 Rectangle{visible:root.underlay;x:root.dock-x;y:root.dock-y;width:root.dock-w;height:72px;border-radius:36px;backdrop-blur:13px;background:#fbfbfcc0;drop-shadow-blur:20px;drop-shadow-color:#00000036;drop-shadow-offset-y:5px;
 Rectangle{border-radius:36px;clip:true;
 Rectangle{border-radius:parent.border-radius;background:@linear-gradient(177deg,#ffffff7a,#ffffff17 48%,#e5e9f22e 78%,#ffffff71);}
 Rectangle{border-radius:36px;border-color:#ffffffda;border-width:1px;}
 Rectangle{width:128px;height:3px;y:1px;x:clamp(shine.mouse-x - 64px,32px,parent.width - 160px);background:@linear-gradient(90deg,#fff0,#fff,#fff0);opacity:shine.has-hover ? 1 : 0;animate opacity{duration:180ms;}}
 shine:=TouchArea{}
 Btn{x:12px;icon:"shuffle";muted:root.mode!="随机播放";plain:root.mode=="随机播放";fire=>{root.action("shuffle",0);}}
 Btn{x:48px;icon:"prev";sz:20px;fire=>{root.action("next",-1);}}
 Btn{x:85px;icon:root.playing ? "pause" : "play";sz:25px;fire=>{root.action("toggle",0);keys.focus();}}
 Btn{x:122px;icon:"next";sz:20px;fire=>{root.action("next",1);}}
 Btn{x:158px;icon:"repeat";muted:root.mode!="单曲循环";plain:root.mode=="单曲循环";fire=>{root.action("repeat",0);}}
 Rectangle{x:201px;y:9px;width:parent.width - 449px;height:54px;border-radius:7px;clip:true;
 Art{x:0;y:0;width:54px;height:54px;pic:root.cover;opacity:root.expansion>0.001 ? 0 : 1;}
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
 if root.page==2 || root.expansion>0.0001:Rectangle{
 clip:true;
 TouchArea{}
 Rectangle{opacity:root.blend;background:#333336;
  Image{source:root.field;image-fit:fill;width:100%;height:100%;}
 }
 if root.panel:TouchArea{clicked=>{root.panel=false;}}
 if root.has-lyrics:Rectangle{
  x:parent.width*0.50 + 2px + 18px*(1 - self.opacity);y:0;width:root.text-w;height:100%;
  opacity:root.show-words && !root.panel ? root.expansion : 0;visible:self.opacity>0.001;
  animate opacity{duration:root.still ? 0ms : 215ms;easing:ease-out;}
  for line in root.verses:Image{x:parent.width * line.left;y:parent.height * line.top;width:parent.width * line.span;height:parent.height * line.extent;source:line.pic;image-fit:fill;}
  TouchArea{enabled:root.show-words && !root.panel;mouse-cursor:pointer;
    changed has-hover=>{if !self.has-hover{root.reader("leave",0);}}
    moved=>{root.reader("move",self.mouse-y/1px);}
    clicked=>{root.reader("click",self.mouse-y/1px);}
    scroll-event(e)=>{root.reader("scroll",e.delta-y/1px);return accept;}
  }
 }
 Rectangle{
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
 fire=>{root.panel=false;root.volume-menu=false;root.song-menu=true;}}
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
 corner:=TouchArea{x:0;y:0;width:root.chrome ? 256px : 195px;height:93px;}
 deck-grip:=TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}visible:root.chrome;x:6px;y:6px;height:42px;width:parent.width - 12px;zoom=>{root.zoom-window();}}
 Frost{x:root.chrome ? 87px : 16px;y:root.chrome ? 9px : 15px;width:132px;height:42px;opacity:(!root.darken || corner.has-hover || deck-grip.hovering || backbtn.over || expandbtn.over || minibtn.over) ? root.expansion : 0;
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
 if !root.can-read:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:154px;text:"获取歌词插件";icon:"plugin";white:true;plain:true;fire=>{root.action("page",15);}}
 if root.can-read && !root.has-lyrics && !root.matching:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:158px;text:"选择本地歌词";icon:"plus";white:true;plain:true;fire=>{root.action("attach",0);}}
 if root.can-read && !root.has-lyrics:T{x:root.center-x - self.width/2;y:parent.height*0.897;height:25px;width:root.deck-w;text:root.sheet-note;horizontal-alignment:center;font-size:13px;color:#ffffffb8;opacity:root.expansion;}
 if root.song-menu:TouchArea{clicked=>{root.song-menu=false;}}
 if root.show-sheet>0:Rectangle{
   width:root.menu-width*(0.62 + root.show-sheet*0.38);height:root.menu-height*(0.31 + root.show-sheet*0.69);
   x:root.menu-x;y:root.menu-y + (1 - root.show-sheet)*(root.meta-y - root.menu-y);
   opacity:min(1,root.show-sheet*1.6);
   border-radius:32px;backdrop-blur:17px;background:#17152488;
   drop-shadow-color:#00000051;drop-shadow-blur:24px;drop-shadow-offset-y:7px;
   Rectangle{border-radius:parent.border-radius;clip:true;
    Rectangle{border-radius:parent.border-radius;border-color:#ffffff44;border-width:1px;background:@linear-gradient(155deg,#ffffff26,#ffffff09 40%,#ffffff14);}
    TouchArea{}
    Rectangle{x:0;y:0;opacity:root.show-sheet*root.show-sheet;
     for label[i] in [root.now-fav ? "取消喜欢" : "喜欢歌曲","选择本地歌词",root.attached ? "恢复自动匹配" : "重新读取歌词",root.crisp ? "恢复背景行虚化" : "让所有歌词清晰",root.still ? "开启动画" : "减少动态效果"]:Rectangle{
       visible:root.can-read || i==0 || i==4;
       x:10px;y:11px + (root.can-read ? i : i/4)*43px;width:root.menu-width - 20px;height:42px;border-radius:18px;background:entry.has-hover ? #ffffff24 : transparent;
       Icon{x:16px;name:["heart","lyrics","repeat","grid","settings"][i];ink:white;width:17px;height:17px;}
       T{x:47px;text:label;color:white;font-size:15px;font-weight:600;}
       entry:=TouchArea{mouse-cursor:pointer;clicked=>{root.song-menu=false;root.action(["like-now","attach","reload","crisp","motion"][i],0);}}
     }
     if root.widgets-player:Btn{x:18px;y:root.can-read ? 414px : 149px;width:root.menu-width - 36px;white:true;plain:true;icon:"plugin";text:"界面扩展";fire=>{root.song-menu=false;root.widget("player","");}}
     Rectangle{x:17px;y:root.can-read ? 229px : 98px;width:root.menu-width - 34px;height:41px;
      T{x:8px;width:56px;font-weight:600;color:white;text:"背景";}
      if root.still:T{x:62px;width:173px;text:"已减少动态效果";horizontal-alignment:center;color:#ffffffbb;font-size:13px;}
      if !root.still:Rectangle{x:62px;width:173px;height:32px;background:#100c171f;border-radius:16px;
       Rectangle{x:2px + (root.still ? 0 : root.flow+2)*42px;height:28px;width:43px;border-radius:14px;background:#ffffffdf;animate x{duration:root.still ? 0ms : 210ms;easing:ease-out;}}
       for option[index] in ["静止","轻柔","标准","活跃"]:Rectangle{x:2px + index*42px;height:100%;width:43px;
        T{text:option;horizontal-alignment:center;vertical-alignment:center;font-size:12px;font-weight:600;color:(root.still ? 0 : root.flow+2)==index ? #343339 : #ffffffed;}
        TouchArea{mouse-cursor:pointer;clicked=>{root.action("flow",index - 2);}}
       }
      }
     }
     if root.can-read:T{x:24px;y:383px;width:root.menu-width - 48px;height:23px;font-size:12px;text:root.sheet-note;color:#ffffffb4;horizontal-alignment:center;}
     if root.can-read:Rectangle{x:23px;y:278px;width:root.menu-width - 46px;height:1px;background:#ffffff36;}
     for tag[i] in ["时间","字号"]:Rectangle{
       visible:root.can-read;x:17px;y:284px + i*47px;width:root.menu-width - 34px;height:42px;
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
 visible:self.opacity>0.001;
 animate opacity{duration:root.still ? 0ms : 210ms;easing:ease-out;}
 y:root.q-top;width:root.q-width;height:root.q-height;
 animate x{duration:root.still ? 0ms : 320ms;easing:cubic-bezier(0.19,0.86,0.22,1);}
 backdrop-blur:19px;background:self.night ? #211f2c99 : #fdfdfee0;border-radius:26px;border-color:self.night ? #ffffff42 : #dddde2;border-width:1px;
 drop-shadow-blur:24px;drop-shadow-color:#00000025;drop-shadow-offset-y:6px;
 Rectangle{border-radius:26px;clip:true;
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
if page==4:Rectangle{
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;}
 Rectangle{background:#ffffffca;}
 Art{x:16px;y:root.chrome ? 41px : (parent.height - self.height)/2;width:root.chrome ? min(98px,parent.height - 54px) : 98px;height:self.width;pic:root.cover;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;width:parent.width - 53px;height:54px;zoom=>{root.zoom-window();}}
 T{x:130px;y:12px;height:25px;width:parent.width - 178px;text:root.actual;font-size:16px;font-weight:700;}
 T{x:130px;y:39px;height:21px;width:parent.width - 179px;text:root.actual-sub;color:#858589;}
 Bar{x:130px;y:64px;width:parent.width - 158px;ratio:root.position;seek(v)=>{root.action("seek",round(v*1000));}}
 Btn{x:parent.width - 44px;y:10px;icon:"mini";fire=>{root.action("restore",0);}}
 for k[i] in ["prev",root.playing ? "pause" : "play","next"]:Btn{x:128px + i*45px;y:parent.height - 45px;icon:k;fire=>{root.action(i==1 ? "toggle" : "next",i - 1);}}
 Bar{x:parent.width - 140px;y:parent.height - 36px;width:106px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 }
 if root.inspector!="" && root.page==15:Rectangle{
  background:#10101632;TouchArea{clicked=>{root.inspector="";}}
  Rectangle{width:486px;height:184px + 45px*root.domains.length;border-radius:22px;backdrop-blur:17px;background:#fffffff5;drop-shadow-color:#08082032;drop-shadow-blur:42px;drop-shadow-offset-y:14px;TouchArea{}
    T{x:24px;y:22px;height:31px;width:parent.width - 82px;font-size:19px;font-weight:700;text:root.permission-title;}
    Btn{x:parent.width - 52px;y:20px;icon:"close";fire=>{root.inspector="";}}
    T{x:24px;y:58px;width:parent.width - 48px;height:58px;color:#616169;text:root.permission-text;wrap:word-wrap;}
    for domain[i] in root.domains:Rectangle{x:24px;y:122px + i*45px;width:parent.width - 48px;height:45px;
      Rectangle{y:0;height:1px;background:#dadade;}
      T{x:0;width:parent.width - 112px;font-weight:600;text:domain.host;}
      Btn{x:parent.width - 98px;width:98px;text:domain.allowed ? "撤销授权" : "允许访问";red:!domain.allowed;fire=>{root.manage(domain.allowed ? "revoke" : "grant",root.inspector,domain.host);}}
    }
    T{x:24px;y:parent.height - 51px;height:36px;width:parent.width - 48px;color:#86868b;font-size:12px;text:"可随时撤销权限。重新安装后需再次授权。";}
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
 if root.widgets-track:Btn{x:248px;y:20px;width:128px;icon:"plugin";plain:true;text:"歌曲扩展";fire=>{root.drawer=false;root.widget("track","");}}
 Btn{x:390px;y:19px;icon:"close";fire=>{root.drawer=false;}}
 T{x:25px;y:65px;width:388px;height:22px;text:"当前选择   "+root.current;color:#77777c;}
 Field{x:25px;y:103px;width:390px;hint:"输入新建或已有的播放列表名称";text <=> root.target;}
 for k[i] in ["加入所选歌曲","批量加入","保存筛选","重命名","上移","下移","移出列表",root.confirm-delete ? "确定删除" : "删除列表","下一首播放","加入待播","导入","导出"]:Btn{
 x:25px + mod(i,2)*200px;y:158px + floor(i/2)*44px;width:190px;text:k;red:i==0 || (root.confirm-delete&&i==7);
 fire=>{if i==7&&!root.confirm-delete{root.confirm-delete=true;}else{root.confirm-delete=false;if i==9{root.action("add",0);}else{root.named(["save","batch","smart","rename","up","down",root.group=="播放队列" ? "unqueue" : "remove","delete","insert","","import","export"][i],i==6 ? root.group : root.target);}root.drawer=false;keys.focus();}}}
 Btn{x:25px;y:427px;width:185px;text:"添加音乐文件夹";plain:true;fire=>{root.drawer=false;root.action("folder",0);}}
 Btn{x:228px;y:427px;width:180px;text:"重新扫描";plain:true;fire=>{root.drawer=false;root.action("scan",0);}}
 }}
 if root.widget-key!="":Rectangle{
  background:#0d0b1a45;TouchArea{clicked=>{root.widget-key="";}}
  Rectangle{width:478px;height:min(root.height - 48px,258px + root.widget-rows.length*36px + (root.widget-choices.length>1 ? 43px : 0px));
   border-radius:24px;backdrop-blur:16px;background:#fffffff3;border-width:1px;border-color:#ffffffda;drop-shadow-blur:32px;drop-shadow-color:#16102142;drop-shadow-offset-y:10px;
   TouchArea{}
   Icon{x:26px;y:23px;width:19px;height:19px;ink:#e62b4d;name:"plugin";}
   T{x:54px;y:18px;height:30px;width:300px;text:"界面扩展";font-size:13px;font-weight:600;color:#d82649;}
   Btn{x:parent.width - 53px;y:17px;icon:"close";fire=>{root.widget-key="";}}
   if root.widget-choices.length>1:ScrollView{x:23px;y:54px;width:parent.width - 46px;height:42px;content-width:root.widget-choices.length*145px;vertical-scrollbar-policy:always-off;
    for which[i] in root.widget-choices:Btn{x:i*145px;y:0;width:136px;red:which.key==root.widget-key;text:which.title;fire=>{root.widget(root.widget-target,which.key);}}
   }
   Rectangle{x:26px;y:root.widget-choices.length>1 ? 104px : 61px;width:parent.width - 52px;height:parent.height - self.y - 80px;
    T{x:0;y:0;height:36px;width:100%;font-size:22px;font-weight:700;text:root.widget-title;}
    T{x:0;y:41px;height:50px;vertical-alignment:top;width:100%;color:#676770;wrap:word-wrap;text:root.widget-summary;}
    for row[i] in root.widget-rows:Rectangle{x:0;y:96px+i*36px;height:36px;width:100%;
     Rectangle{y:0;height:1px;background:#dcdce080;}
     T{x:0;width:107px;color:#74747a;text:row.label;}
     T{x:118px;width:parent.width - 118px;horizontal-alignment:right;font-weight:600;text:row.value;}
    }
   }
   for action[i] in root.widget-actions:Btn{x:24px+i*145px;y:parent.height - 59px;width:136px;red:i==0;text:action;fire=>{root.choose-widget(i);}}
  }
 }
 if root.chrome:WindowLights {
  x:13px; y:root.page==4 ? 9px : 17px;
  focused:root.window-focused; zoomed:root.maximized; mini:root.page==4; reduced:root.still;
  dismiss=>{root.close();} minimize=>{root.minimized=true;} zoom=>{root.zoom-window();}
 }
}
}
