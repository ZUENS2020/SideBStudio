slint::slint! {
#[edition = "1.19"]
import { WindowLights, TitleStrip } from "window.slint";
export { Skin } from "controls.slint";
import { Skin, T, Icon, Btn, GlassPill } from "controls.slint";
import { Preferences, SettingsSidebar, OutputChoice, Addon } from "preferences.slint";
import { EdgeScroll } from "edge-scroll.slint";
import { ScrollView } from "std-widgets.slint";
export struct VerseImage {pic:image,left:float,top:float,span:float,extent:float}
export struct Widget {key:string,title:string,badge:string}
export struct UiBlock {col:int,line:int,span:int,kind:string,label:string,value:string}
export struct FieldValue {label:string,value:string}
export struct Access {host:string,allowed:bool}
export struct MenuEntry {key:string,label:string,icon:string,split:bool}
export struct MusicFolder { name:string, label:string, path:string, count:int }
export struct Row { id:int, num:string, title:string, artist:string, sub:string, idx:int, selected:bool, focused:bool, art:image, album:string, active:bool, fav:bool, words:bool }
export struct Tile { name:string, sub:string, art:image, index:int }
component Tick inherits Rectangle {
 in property<bool> checked;
 width:17px;height:17px;border-radius:8.5px;
 background:checked ? #f03152 : #ffffff74;
 border-width:checked ? 0px : 1.2px;border-color:#bcbcc3;
 if checked:Path{width:11px;height:11px;viewbox-width:12;viewbox-height:12;stroke:#fff;stroke-width:1.8px;stroke-line-cap:round;stroke-line-join:round;commands:"M1.5 6.2 L4.55 9.1 L10.5 2.8";}
}
component Disclosure inherits Rectangle {
 in property<string> title;
 in property<bool> expanded;
 in property<bool> still;
 in property<length> arrow-x;
 callback toggle();
 accessible-role:button;
 accessible-label:root.title + (root.expanded ? "，已展开" : "，已收起");
 accessible-action-default=>{root.toggle();}
 height:32px;
 T{x:0;width:root.arrow-x;text:root.title;font-size:12px;font-weight:650;color:hit.has-hover ? #36363c : #717179;}
 // The source glyph points left. Rotate clockwise from right to down.
 Icon{x:root.arrow-x;y:9px;width:14px;height:14px;name:"back";ink:hit.has-hover ? #43434a : #797981;
  transform-origin:{x:7px,y:7px};transform-rotation:root.expanded ? -90deg : -180deg;
  animate transform-rotation{duration:root.still ? 0ms : 142ms;easing:ease-out;}
 }
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.toggle();}}
}
component Nav inherits Rectangle {
 in property<string> title;
 in property<string> icon;
 in property<bool> active;
 in property<bool> highlight;
 in property<string> badge;
 callback fire();
 accessible-role:button;accessible-label:root.title;accessible-action-default=>{root.fire();}
 height:36px;border-radius:10px;animate background{duration:145ms;}background:highlight ? #ffffffdc : active ? #2020340f : hit.has-hover ? #1c203309 : transparent;
 border-width:highlight ? 1.35px : 0px;border-color:#eb3152;
 Icon{x:13px;name:root.icon;ink:root.active || root.highlight ? Skin.accent : #36363a;width:18px;height:18px;}
 T{x:43px;width:parent.width - (root.badge=="" ? 50px : 92px);text:root.title;color:root.active ? Skin.accent : #212126;font-weight:root.active ? 600 : 400;}
 if root.badge!="":T{x:parent.width - 55px;width:42px;text:root.highlight ? "+" : root.badge;font-size:12px;horizontal-alignment:right;color:root.highlight ? #df2043 : #73737b;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Field inherits Rectangle {
 height:33px;background:#ffffffbc;border-radius:16px;border-width:1px;border-color:input.has-focus ? #ec3155 : #dedee1;
 in property<string> hint;
 in property<bool> search;
 in-out property<string> text <=> input.text;
 public function begin(){input.focus();}
 callback focused();callback edited(string); callback accepted;callback dismiss();
 if search:Icon {x:9px;name:"search";ink:#808086;width:15px;height:15px;}
 T{x:input.x;width:input.width;color:#929298;font-size:13px;text:input.text=="" ? root.hint : "";}
 input:=TextInput {
  key-pressed(e)=>{if e.text==Key.Escape{root.dismiss();return accept;}return reject;}
  changed has-focus=>{if self.has-focus{root.focused();}}x:root.search ? 31px : 10px;width:parent.width - self.x - 23px;height:100%;vertical-alignment:center;color:#241f2a;single-line:true;font-size:14px;edited=>{root.edited(self.text);}accepted=>{root.accepted();}}
 if text!="":Btn {x:parent.width - 24px;width:22px;icon:"close";sz:14px;muted:true;fire=>{root.text="";root.edited("");}}
}
component Bar inherits Rectangle {
 in property<float> ratio;
 in property<color> ink:#77777d;
 in property<bool> light;
 callback seek(float);
 height:16px;
 Rectangle {height:4px;border-radius:2px;background:root.light ? #ffffff4a : #dcdce0;}
 Rectangle {x:0;height:4px;border-radius:2px;width:parent.width * root.ratio;background:root.light ? #ffffffef : root.ink;}
 Rectangle {x:parent.width * root.ratio - 5px;width:10px;height:10px;property<float> grow:drag.pressed ? 1.35 : drag.has-hover ? 1.2 : 1;transform-scale-x:grow*100%;transform-scale-y:grow*100%;animate grow{duration:140ms;easing:ease-out;}border-radius:self.width/2;background:white;border-width:1px;border-color:root.light ? #ffffff92 : #c9c9cd;}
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
 in property<bool> bare;
 in property<string> icon;
 in property<bool> selected;
 in property<length> inset;
 out property<bool> over:pad.has-hover;
 in property<bool> dim;
 in property<length> size:20px;
 callback fire();
 width:42px;height:42px;border-radius:self.height/2;
 accessible-role:button;
 accessible-label:root.icon;
 accessible-action-default=>{root.fire();}
 Rectangle{
   width:parent.width - root.inset*2;height:parent.height - root.inset*2;border-radius:self.height/2;
   background:root.bare ? transparent : pad.pressed ? #ffffff41 : root.selected ? #ffffffd8 : pad.has-hover ? #ffffff22 : transparent;
   animate background {duration:145ms;easing:ease-out;}
 }
 property<float> lift:pad.pressed ? 0.92 : pad.has-hover ? 1.06 : 1;
 animate lift{duration:155ms;easing:cubic-bezier(0.20,0.7,0.28,1);}
 Icon{name:root.icon;width:ceil(root.size/2px)*2px;height:self.width;
  transform-origin:{x:self.width/2,y:self.height/2};
  transform-scale-x:root.lift*100%;transform-scale-y:root.lift*100%;
  ink:root.selected ? #37373a : root.dim && !pad.has-hover ? #ffffff9b : white;}
 pad:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component GlassControl inherits Rectangle {
 // Let the lens see the actual album colours. A translucent shadow
 // drawn under this item would colour the whole centre a second time.
 in property<bool> flat;
 border-radius:min(22px,self.height/2);backdrop-blur:flat ? 0px : 11px;
 background:flat ? #222231b8 : transparent;
 border-width:flat ? 1px : 0px;border-color:#ffffff38;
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
 // The volume thumb travels inside the track. Fill to its center so
 // the seam stays under it at either end and throughout the press animation.
 Rectangle{x:0;width:root.mini ? root.thumb-width/2 + (parent.width - root.thumb-width)*root.display : parent.width*root.display;height:100%;border-radius:root.mini ? 0px : parent.border-radius;background:root.mini || grip.has-hover ? #fffffff0 : #ffffff9f;animate background{duration:140ms;}}
 }
 property<length> thumb-width:min(root.width,grip.pressed ? 28px : grip.has-hover ? 25px : 21px);
 animate thumb-width {duration:125ms;easing:ease-out;}
 if root.mini:Rectangle{
   width:root.thumb-width;
   height:grip.pressed ? 16px : grip.has-hover ? 14px : 12px;
   x:(parent.width - self.width)*root.display;border-radius:self.height/2;background:white;
   animate height {duration:125ms;easing:ease-out;}
 }
 if !mini:T{x:0;y:26px;width:45%;height:18px;text:grip.pressed ? root.stamp(root.display*root.seconds) : root.elapsed;color:grip.has-hover ? #ffffffcc : #ffffff73;font-size:clamp(11px,root.size*1.75,15px);font-weight:600;}
 if !mini:T{x:parent.width*0.55;y:26px;width:45%;height:18px;text:grip.pressed ? "−"+root.stamp((1 - root.display)*root.seconds) : root.rest;color:grip.has-hover ? #ffffffcc : #ffffff73;font-size:clamp(11px,root.size*1.75,15px);font-weight:600;horizontal-alignment:right;}
 grip:=TouchArea{mouse-cursor:pointer;pointer-event(e)=>{if e.kind==PointerEventKind.up && e.button==PointerEventButton.left {root.seek(clamp(self.mouse-x/self.width,0,1));}}
 moved=>{if self.pressed && root.mini{root.seek(root.display);}}}
}

export component Studio inherits Window {
 in property<string> ui-font;
 default-font-family:root.ui-font;
 title:"Side B";icon:@image-url("icons/app.svg");preferred-width:1180px;preferred-height:758px;
 in property<string> mini-line;
 in property<string> mini-secondary;
 in-out property<bool> mini-translated:false;
 // Before the first line, never substitute the track byline.
 out property<string> mini-caption:root.mini-line=="" ? "" : root.mini-translated && root.mini-secondary!="" ? root.mini-secondary : root.mini-line;
 callback mini-clock();
 Timer{running:root.page==4 && root.playing && !root.minimized;interval:65ms;triggered=>{root.mini-clock();}}
 in-out property<bool> mini-pinned:false;
 always-on-top:page==4 && root.mini-pinned;
 min-width:page==4 ? 540px : 930px;min-height:page==4 ? 146px : 610px;
 max-width:page==4 ? 540px : 32767px;max-height:page==4 ? 146px : 32767px;background:root.skin-canvas;
 in property<bool> custom-frame:true;
 in property<bool> flat-bar;
 in property<bool> direct-drag;
 callback drag-window();
 in property<bool> window-focused:true;
 no-frame:root.custom-frame;
 resize-border-width:root.page!=4 && root.custom-frame && !root.full-screen && !root.maximized ? 6px : 0px;
 property<bool> chrome:root.custom-frame && !root.full-screen;
 function zoom-window() { if root.page==4 {root.action("restore",0);} else if !root.full-screen {root.maximized=!root.maximized;} }
 in property<float> probe-scroll;
 property<float> scroll-test:root.probe-scroll;
 animate scroll-test{duration:1320ms;easing:ease-in-out;}
 in property<[Row]> songs;
 in property<[Tile]> albums;
 in property<[int]> picks;
 in property<[string]> lists;
 in property<[MusicFolder]> sources;
 in property<int> collection:-1;
 in property<int> marks;
 in property<int> copy-count;
 in-out property<int> source-dialog;
 in-out property<int> drop-folder:-2;
 property<string> detach-path;
 property<string> detach-name;
 callback drop-track(int,int);
 in-out property<int> grabbed:-1;
 in-out property<bool> track-dragging;
 property<int> track-target:-1;
 property<int> drag-number:1;
 property<length> track-x;
 property<length> track-y;
 public function end-track-drag(){
    root.grabbed=-1;root.track-dragging=false;root.track-target=-1;
 }
 public function move-track-drag(x:length,y:length) {
    root.track-x=x;root.track-y=y;
    root.track-dragging=true;
    root.track-target=x<root.side ? root.drop-at(x,y) : -1;
 }
 public function finish-track-drag(x:length,y:length) {
    if root.grabbed>=0 && x<root.side {
      let target=root.drop-at(x,y);
      if target>=0 {root.drop-track(target,root.grabbed);}
    }
    root.end-track-drag();
 }
 in property<bool> folders-collapsed;
 in property<bool> playlists-collapsed;
 property<float> folder-open:root.folders-collapsed ? 0 : 1;
 property<float> list-open:root.playlists-collapsed ? 0 : 1;
 animate folder-open, list-open {duration:root.still ? 0ms : 240ms;easing:cubic-bezier(0.24,0.82,0.28,1);}
 property<length> folder-height:max(1,sources.length)*37px * root.folder-open;
 property<length> folder-space:53px + root.folder-height;
 property<length> list-space:max(1,lists.length - 6)*37px * root.list-open;
 property<length> folder-top:393px;
 property<bool> displaying-source:browser==1 && collection>=0;
 property<bool> all-songs:browser==1 && collection<0 && group=="全部歌曲" && query=="";
 property<bool> has-actions:displaying-source || all-songs;
 changed collection=>{tableview.content-y=0px;}
 changed group=>{tableview.content-y=0px;}
 public pure function active-target() -> int {
   if root.page==2 || root.page==4 || root.source-dialog!=0 || root.drawer || root.create || root.widget-key!="" || root.panel || root.inspector!="" {return -2;}
   return root.displaying-source ? root.collection : -1;
 }
 public pure function drop-at(x:length,y:length) -> int {
   if x<0px || x>=root.width || y<0px || y>=root.height || root.active-target()==-2 {return -2;}
   if x<root.side {
     if root.preferences || root.folders-collapsed || y<side-scroll.y || y>=side-scroll.y+side-scroll.height {return -1;}
     let offset=y - side-scroll.y - side-scroll.content-y - root.folder-top;
     if offset>=root.folder-height {return -1;}
     let row=floor((offset + (1 - root.folder-open)*9px)/37px);
     return row>=0 && row<root.sources.length ? row : -1;
   }
   return root.active-target();
 }
 function show-sources(){keys.focus();root.source-dialog=1;}
 function remove-source(n:string,p:string){root.detach-name=n;root.detach-path=p;root.source-dialog=3;}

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
 pure callback filter-addons([Addon],string,int)->[Addon];
 in property<[Addon]> addons;
 in property<string> app-version;
 in property<string> update-message;
 in property<string> update-action;
 in property<bool> checking-update;
 callback check-update();
 in property<bool> market-open;
 in property<string> addon-notice;
 in property<bool> installing;
 in property<[Access]> domains;
 in property<string> permission-title;
 in property<string> permission-text;
 in-out property<string> inspector;
 in-out property<string> removing;
 callback manage(string,string,string);
 in property<int> display-hz;
 in property<int> fps-limit;
 in property<bool> can-read;
 in property<bool> matching;
 in property<string> sheet-note;
 in property<string> lyric-directory;
 in property<bool> can-script;
 in property<bool> can-effect;
 in property<[string]> scripts;
 in property<[string]> effects;
 in property<[OutputChoice]> devices;
 in property<bool> checking-outputs;
 in property<bool> output-missing;
 in property<int> tracks;
 in property<int> preset;
 property<bool> preferences:browser==3 || (browser>=5 && browser<=8) || (browser>=14 && browser<=16);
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
 property<string> mode-icon:root.mode=="随机播放" ? "shuffle" : root.mode=="单曲循环" ? "repeat-one" : root.mode=="顺序播放" ? "ordered" : "repeat";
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
 property<int> last-library:12;
 changed browser=>{if !root.preferences && root.last-library!=root.browser {gridview.content-y=0px;root.grid-anchor=0;root.grid-residual=0px;tableview.content-y=0px;root.last-library=root.browser;}}
 changed chunk=>{gridview.content-y=0px;root.grid-anchor=0;root.grid-residual=0px;tableview.content-y=0px;}
 // The backdrop finishes before the cover, avoiding a full rebuild
 // of the library beneath an almost opaque surface on high-DPI displays.
 property<float> blend: min(1,root.expansion*1.15);
 out property<bool> underlay:root.page!=4 && root.blend<1;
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
 property<length> q-top:root.page==2 ? max(68px,root.height*0.0875) : 16px;
 property<length> q-height:root.page==2 ? root.height - root.q-top - max(84px,root.q-top) : root.height - 112px;
 out property<float> queue-height:root.q-height/1px;
 in property<int> cursor;
 in property<image> field;
 in property<image> large-art;
 in property<image> outgoing;
 in property<bool> changing;
 in property<float> duration-s;
 // Mini is a different layout of the current player. Keep its navigation
 // progress, but do not draw the large player or retain its textures in mini.
 in property<bool> mini-playback;
 property<float> deck-progress:root.page==2 || (root.page==4 && root.mini-playback) ? 1 : 0;
 out property<float> expansion:root.page==4 ? 0 : root.deck-progress;
 animate deck-progress {duration:root.still || root.page==4 ? 0ms : root.page==2 ? 420ms : 380ms;easing:cubic-bezier(0.21,0.78,0.22,1);}
 out property<float> dissolve:root.changing ? 0 : 1;
 animate dissolve {duration:root.changing || root.still ? 0ms : 360ms;easing:ease-out;}
 in property<int> hover-zone;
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
 // Every control uses the same live bounds as the native surface.
 property<length> visual-width:root.width;
 property<length> visual-height:root.height;
 property<length> deck-w:min(root.visual-width*0.37,root.visual-height*0.42);
 property<bool> lyrics-visible:root.has-lyrics && root.show-words && !root.panel;
 property<float> artwork-column:root.lyrics-visible || root.panel ? 0.25 : 0.5;
 property<length> center-x:root.visual-width*root.artwork-column;
 property<length> artwork-y:root.visual-height*0.38;
 property<length> meta-y:root.visual-height*0.634;
 property<length> text-w:min(self.width*0.4375,self.height*0.84);
 out property<float> column-width:text-w/1px;
 out property<float> song-size:clamp(29px,min(self.width*0.038,self.height*0.054),76px)/1px;
 property<length> menu-width:274px;
 property<length> menu-height:(root.can-read ? 465px : 198px) + (root.widgets-player ? 46px : 0px);
 property<length> menu-x:root.center-x + root.deck-w/2 - 34px;
 property<length> menu-y:min(root.meta-y + 9px,root.height - root.menu-height - 24px);
 animate artwork-column{duration:root.still || root.page!=2 ? 0ms : 490ms;easing:cubic-bezier(0.2,0.82,0.16,1);}
 property<float> show-sheet:root.song-menu ? 1 : 0;
 animate show-sheet{duration:root.still ? 0ms : 250ms;easing:cubic-bezier(0.18,0.9,0.28,1);}

 in property<bool> still;
 in property<int> flow;
 // White foreground and a restrained dimming layer travel together over
 // media. The surrounding page stays unchanged. A plain list needs neither.
 out property<length> home-scroll;
 property<length> available:max(1px,root.width - root.side - 62px);
 // Keep the two baselines independent of integer column counts. Once all
 // six recommendations fit, let the row grow continuously on wide screens.
 property<length> home-step:min(root.skin-tile*1px + 15px, (root.available + 6px)/3);
 property<int> home-fit:clamp(floor((root.available + 6px)/root.home-step),3,6);
 property<int> home-count:0;
 out property<int> home-cols:root.home-count==0 ? root.home-fit : root.home-count;
 property<bool> flow-shelf:!root.still && root.page!=4 && !root.maximized && !root.full-screen;
 out property<length> home-target-tile:max(root.home-step,(root.available + 6px)/6) - 18px;
 property<length> home-tile:round(root.home-target-tile/1px)*1px;
 out property<length> home-card-height:root.home-tile;
 property<length> home-height:root.home-card-height;
 property<length> recent-height:root.albums.length==0 ? 0px : (1 + clamp(root.albums.length - root.grid-span,0,1))*(root.w + 67px);
 property<length> home-end:82px + root.home-scroll + root.home-height + 125px + root.recent-height - 67px;
 // Cache just the bounded cover rows, never the scrolling viewport or
 // the glass itself. Screen-size limits also bound the high-DPI backing.
 property<bool> cache-covers:root.underlay && !root.flat-bar && root.width<=3840phx && root.home-height + root.recent-height<=1400phx;
 property<length> grid-end:125px + gridview.content-y + ceil(root.albums.length/root.columns)*(root.w + 73px) - 73px;
 // At the last row, the amount of visible artwork can change by a single
 // pixel or a whole wheel step. Never flip the entire lens at its midline.
 property<length> art-end:root.browser==12 ? root.home-end : root.grid && root.chunks<=1 ? root.grid-end : 0px;
 property<float> art-coverage:root.albums.length>0 ? clamp((root.art-end - root.dock-y)/64px,0,1) : 0;
 animate art-coverage{duration:root.still || (!root.grid && root.browser!=12) ? 0ms : 100ms;easing:ease-out;}
 property<bool> over-art:root.art-coverage>=0.91;
 // If even the last caption clears the lens, the background is known.
 // Avoid a GPU backdrop blend per glyph on tall windows.
 property<bool> on-paper:(root.browser==12 || (root.grid && root.chunks<=1)) && root.albums.length>0 && root.art-end + 78px<root.dock-y && root.art-coverage<0.001;
 property<length> dock-w:min(846px,root.width - root.side - 38px);
 property<length> dock-x:clamp(root.side + (root.visual-width - root.side - dock-w)/2,root.side,root.width - root.dock-w);
 property<length> dock-y:root.height - 90px;
 callback refract();
 changed width=>{root.refract();}
 changed height=>{root.refract();}
 changed panel=>{if root.panel{root.song-menu=false;}else{root.queue-window();}}
 property<float> modal:root.drawer || root.create || root.source-dialog!=0 ? 1 : 0;
 animate modal{duration:root.still ? 0ms : 180ms;easing:ease-out;}
 changed page=>{root.controls=true;root.panel=false;root.song-menu=false;root.volume-menu=root.page==2;}
 in property<[string]> cache-names;
 in property<string> cache-path;
 in property<string> cache-note;
 in property<bool> cache-loading;
 in-out property<string> target;
 in-out property<string> query;
 in-out property<bool> drawer;
 in-out property<bool> create;
 in property<string> detail-by;
 in property<[MenuEntry]> command-items;
 in property<[string]> editable-lists;
 in property<string> menu-title;
 in-out property<int> menu-cursor:-1;
 in-out property<string> form-error;
 in property<string> playlist-source;
 in property<string> editor:"create";
 property<length> command-x:root.width - 64px;
 property<length> command-y:94px;
 function open-actions(x:length,y:length,idx:int){
    keys.focus();
    root.command-x=x;
    root.command-y=y;
    root.action(idx>=0 ? "track-actions" : "group-actions",idx);
 }
 function run-command(k:string) {
    root.drawer=false;
    keys.focus();
    if k=="folders"{root.show-sources();}
    else if k=="widget"{root.widget("track","");}
    else if k=="smart" || k=="save" || k=="delete" || k=="rename" || k=="batch"{root.named("editor",k);}
    else if k=="pick" || k=="copy-song" || k=="scan" || k=="mark-all" || k=="add"{root.action(k,0);}
    else {root.named(k,k=="remove" ? root.group : "");}
 }
 function submit-list(){
   root.action("submit-list",0);
   if !root.create {keys.focus();}
 }

 in property<color> skin-canvas:#fff;
 in property<color> skin-side:#f4f4f6;
 in property<int> skin-width:0;
 in property<int> skin-tile:208;
 in property<int> skin-radius:14;
 in property<string> skin-heading:"为你精选";
 in property<[Widget]> home-tools;
 in property<bool> widget-page;
 in property<[UiBlock]> widget-blocks;
 in property<int> widget-lines;
 property<length> side:page==4 ? 0px : root.skin-width>0 ? min(root.skin-width*1px,max(197px,self.width - 640px)) : clamp(round(self.width*0.19/1px)*1px,197px,238px);
 property<int> grid-count:0;
 property<int> grid-fit:max(3,floor((root.available + 18px)/178px));
 out property<int> columns:root.grid-count==0 ? root.grid-fit : root.grid-count;
 // Only the second row's origin moves. Nothing is reparented mid-flight.
 property<float> grid-span:root.columns;
 animate grid-span{duration:root.flow-shelf && root.browser==12 ? 360ms : 0ms;easing:cubic-bezier(0.36,0,0.25,1);}
 out property<length> target-tile:160px;
 property<length> stride:178px;
 property<length> w:root.target-tile;
 property<int> grid-anchor:0;
 property<length> grid-residual:0px;
 changed available=>{
    // Keep an existing last card inside the right margin on a small reversal.
    if root.home-count==0 || root.home-fit>root.home-count || root.available + 18px<root.home-count*root.home-step {
        root.home-count=root.home-fit;
    }
    if root.grid-count==0 || root.grid-fit>root.grid-count || root.available + 30px<root.grid-count*178px {
        root.grid-count=root.grid-fit;
    }
 }
 changed columns=>{
    if root.grid && root.grid-anchor>0 && gridview.content-y<0px {
        gridview.content-y=clamp(-floor(root.grid-anchor/root.columns)*(root.w + 73px) - root.grid-residual,min(0px,gridview.height - gridview.content-height),0px);
    }
    root.refract();
 }
 changed home-cols=>{root.refract();}
 property<bool> grid:browser==0 || browser==9 || browser==10;
 property<bool> table:browser==1 || browser==11;
 callback action(string,int);
 callback named(string,string);
 forward-focus:keys;
 keys:=FocusScope {key-pressed(e)=>{
 if e.text==Key.Escape && root.grabbed>=0 {root.end-track-drag();return accept;}
 if root.drawer {
    if e.text==Key.Escape{root.drawer=false;}
    else if e.text==Key.DownArrow || e.text==Key.UpArrow {
       let n=root.command-items.length;
       if n>0 {root.menu-cursor=mod(max(root.menu-cursor,e.text==Key.UpArrow ? 0 : -1) + (e.text==Key.DownArrow ? 1 : n - 1),n);}
    }
    else if e.text==Key.Return && root.menu-cursor>=0 {root.run-command(root.command-items[root.menu-cursor].key);}
    return accept;
 }
 if root.create {
    if e.text==Key.Escape{root.create=false;keys.focus();}
    else if e.text==Key.Return && root.editor!="delete" {root.submit-list();}
    return accept;
 }
 if root.inspector!=""{if e.text==Key.Escape{root.inspector="";}return accept;}
 if root.source-dialog!=0{if e.text==Key.Escape{root.action("cancel-source",0);}return accept;}
 if root.widget-key!=""{if e.text==Key.Escape{root.widget-key="";}return accept;}
 if root.page==2{
   if e.text==Key.Escape{if root.song-menu{root.song-menu=false;}else if root.panel{root.panel=false;}else{root.action("listen",0);}return accept;}
   if e.text==Key.DownArrow || e.text==Key.UpArrow{root.reader("scroll",e.text==Key.DownArrow ? -100 : 100);return accept;}
   if e.text=="l" && root.has-lyrics{root.toggle-words();return accept;}
   if e.text=="f" || e.text==Key.F11{root.action("full",0);return accept;}
   if e.text==Key.Return{root.action("toggle",0);return accept;}
 }
 if root.preferences && root.page!=2 && !root.panel && root.inspector=="" {
   if e.text==Key.Escape {root.action("settings-back",0);return accept;}
   if e.text==Key.DownArrow || e.text==Key.UpArrow || e.text==Key.Return{return accept;}
 }
 if root.table && !root.drawer && !root.create && !root.panel && root.page!=2{
  if e.modifiers.control && (e.text=="a" || e.text=="A"){root.action("mark-all",0);return accept;}
  if e.text==Key.Escape && root.marks>0{root.action("unmark",0);return accept;}
 }
 if e.text==" "{root.action("toggle",0);return accept;}
 if e.text==Key.DownArrow{root.action("step",1);return accept;}
 if e.text==Key.UpArrow{root.action("step",-1);return accept;}
 if e.text==Key.Return{root.action("enter",0);return accept;}
 if e.text==Key.Escape{if root.inspector!=""{root.inspector="";}else if root.panel{root.panel=false;}else if root.create{root.create=false;}else if root.drawer{root.drawer=false;}else{root.action("back",0);}return accept;}
 if e.text==Key.RightArrow{root.action("next",1);return accept;}
 if e.text==Key.LeftArrow{root.action("next",-1);return accept;}
 return reject;}}
 if root.preferences && root.underlay:Rectangle{background:#f7f7f9;}
 Rectangle{visible:root.underlay;x:0;y:0;width:root.side;height:100%;background:root.skin-side;
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;opacity:0.085;}
 Rectangle{x:parent.width - 1px;width:1px;background:#dedee0;}
 Image{x:root.chrome ? root.side - 97px : 21px;y:root.chrome ? 19px : 21px;width:root.chrome ? 22px : 29px;height:self.width;source:@image-url("icons/app.svg");}
 T{x:root.chrome ? root.side - 68px : 59px;y:root.chrome ? 12px : 17px;height:36px;text:"Side B";font-weight:800;font-size:root.chrome ? 17px : 22px;letter-spacing:-0.6px;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;height:55px;width:parent.width - 6px;zoom=>{root.zoom-window();}}
 Rectangle{visible:!root.preferences;x:0;y:0;width:100%;height:100%;
 Field{x:15px;y:69px;width:parent.width - 30px;search:true;hint:"搜索";dismiss=>{keys.focus();if root.query!=""{root.query="";root.named("search","");}else{root.action("back",0);}}focused=>{if root.query==""{root.action("nav",8);}}text <=> root.query;edited(s)=>{root.named("search",s);}accepted=>{root.action("enter",0);keys.focus();}}
 Nav{x:11px;y:111px;width:parent.width - 24px;title:"主页";active:root.browser==12;icon:"grid";fire=>{keys.focus();root.action("nav",7);}}
 side-scroll:=EdgeScroll{edge:8px;x:8px;y:158px;width:parent.width - 16px;height:parent.height - 219px;content-height:403px + root.folder-space + root.list-space + (root.widgets-side.length>0 ? 41px + root.widgets-side.length*37px : 0px);
 T{x:14px;y:3px;height:25px;text:"资料库";font-size:12px;font-weight:700;color:#808086;}
 for item[i] in ["最近添加","艺人","专辑","全部歌曲","喜欢的歌曲","最近播放","常听歌曲"]:Nav{
 x:3px;y:32px + i*37px;width:root.side - 27px;title:item;icon:["time","artist","album","music","heart","list","star"][i];
 active:i==0 ? root.browser==0 : i==1 ? root.browser==10 : i==2 ? root.browser==9 : root.browser==1 && root.collection<0 && root.query=="" && root.group==["","","","全部歌曲","我喜欢的","最近播放","常听歌曲"][i];
 fire=>{keys.focus();root.action("nav",i);}
 }
 Nav{x:3px;y:291px;width:root.side - 27px;title:"歌词缓存";active:root.browser==17;icon:"lyrics";fire=>{keys.focus();root.action("nav",9);}}
 Rectangle{x:14px;y:343px;height:1px;width:root.side - 48px;background:#dfdfe2;}
 Disclosure{x:14px;y:355px;width:root.side - 80px;title:"音乐文件夹";arrow-x:64px;expanded:!root.folders-collapsed;still:root.still;toggle=>{keys.focus();root.action("toggle-folders",0);}}
 Btn{x:root.side - 60px;y:355px;icon:"plus";plain:true;accessible-label:"添加音乐文件夹";fire=>{keys.focus();root.action("folder",0);}}
 Rectangle{x:0;y:root.folder-top;width:root.side - 16px;height:root.folder-height;clip:true;visible:root.folder-open>0;
  Rectangle{y:(root.folder-open - 1)*9px;opacity:root.folder-open;height:max(1,root.sources.length)*37px;
   if root.sources.length==0:Nav{x:3px;y:0px;width:root.side - 27px;title:"添加文件夹";icon:"folder";fire=>{keys.focus();root.action("folder",0);}}
   for folder[i] in root.sources:Rectangle{x:3px;y:i*37px;width:root.side - 27px;height:36px;
    Nav{width:100%;title:folder.label;badge:folder.count;icon:"folder";active:root.displaying-source && root.collection==i;
     highlight:root.track-target==i || root.drop-folder==i;
     fire=>{keys.focus();root.action("collection",i);}
    }
   }
  }
 }
 Rectangle{x:14px;y:343px + root.folder-space;height:1px;width:root.side - 48px;background:#dfdfe2;}
 Disclosure{x:14px;y:355px + root.folder-space;width:root.side - 80px;title:"播放列表";arrow-x:53px;expanded:!root.playlists-collapsed;still:root.still;toggle=>{keys.focus();root.action("toggle-lists",0);}}
 Btn{x:root.side - 60px;y:355px + root.folder-space;icon:"plus";plain:true;accessible-label:"新建播放列表";fire=>{keys.focus();root.named("editor","create");}}
 Rectangle{x:0;y:root.folder-top + root.folder-space;width:root.side - 16px;height:root.list-space;clip:true;visible:root.list-open>0;
  Rectangle{y:(root.list-open - 1)*9px;opacity:root.list-open;height:max(1,root.lists.length - 6)*37px;
   if root.lists.length<=6:Btn{x:8px;y:0px;width:148px;text:"新建播放列表";icon:"plus";plain:true;fire=>{keys.focus();root.named("editor","create");}}
   for name[i] in root.lists:Rectangle{x:3px;y:(i - 6)*37px;width:root.side - 27px;height:36px;visible:i>=6;
   Nav{width:100%;title:name;icon:"list";active:root.browser==1 && root.group==name;fire=>{keys.focus();root.named("list",name);}}}
  }
 }
 if root.widgets-side.length>0:Rectangle{x:0;y:401px + root.folder-space + root.list-space;width:root.side - 24px;height:34px+root.widgets-side.length*37px;
  T{x:14px;y:0;height:25px;text:"扩展";font-size:12px;font-weight:700;color:#808086;}
  for side-widget[i] in root.widgets-side:Rectangle{x:3px;y:30px + i*37px;width:root.side - 27px;height:36px;
   Nav{width:100%;title:side-widget.title;icon:"plugin";fire=>{keys.focus();root.widget("sidebar",side-widget.key);}}
   if side-widget.badge!="":Rectangle{x:parent.width - 64px;width:60px;height:22px;border-radius:11px;background:#e6e6eb;
    T{font-size:11px;font-weight:600;text:side-widget.badge;color:#696970;horizontal-alignment:center;}
   }
  }
 }

 }
 Rectangle{x:17px;y:parent.height - 58px;height:1px;width:parent.width - 34px;background:#dedee2;}
 Nav{x:11px;y:parent.height - 47px;width:parent.width - 23px;title:"设置";icon:"settings";fire=>{keys.focus();root.action("page",16);}}
 }
 if root.preferences:SettingsSidebar{
  x:0px;y:65px;width:root.side;height:parent.height - 65px;
  pane:root.browser;can-script:root.can-script;can-effect:root.can-effect;widgets-settings:root.widgets-settings;
  back=>{keys.focus();root.action("settings-back",0);}
  go(n)=>{keys.focus();root.action("page",n);}
  widgets=>{root.widget("settings","");}
 }
 }
 Rectangle{visible:root.underlay;cache-rendering-hint:root.expansion>0 && root.underlay && !(root.browser==12 && root.cache-covers);x:root.side + 31px;y:24px;width:parent.width - root.side - 62px;height:parent.height - (root.grid || root.table || root.browser==12 ? 30px : 115px);
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x: -31px;y: -18px;height:57px;width:parent.width + 56px;zoom=>{root.zoom-window();}}
 if root.browser==17:Rectangle{
 T{x:0;y:0;height:46px;text:"歌词缓存";font-size:28px;font-weight:800;}
 Btn{x:parent.width - 182px;y:9px;width:62px;plain:true;text:root.cache-loading ? "读取中" : "刷新";fire=>{root.action("refresh-lyric-cache",0);}}
 Btn{x:parent.width - 112px;y:9px;width:112px;icon:"folder";text:"打开文件夹";fire=>{root.action("open-lyric-cache",-1);}}
 T{x:1px;y:46px;height:21px;width:parent.width - 2px;color:#737378;font-size:13px;text:root.cache-path;}
 if root.cache-names.length==0:T{width:100%;horizontal-alignment:center;color:#808086;text:root.cache-loading ? "正在读取…" : root.cache-note;}
 cache-list:=EdgeScroll{edge:31px;y:88px;x:0;width:100%;height:parent.height - 88px;content-height:root.cache-names.length*44px;
 for name[i] in root.cache-names:Rectangle{x:0;y:i*44px;height:44px;width:root.width - root.side - 62px;
 if self.y + cache-list.content-y > -132px && self.y + cache-list.content-y < cache-list.height + 88px:Rectangle{
 background:mod(i,2)==0 ? #f6f6f8 : transparent;border-radius:7px;
 Icon{x:12px;width:17px;height:17px;ink:#737378;name:"lyrics";}
 T{x:40px;width:parent.width - 126px;font-size:13px;text:name;}
 Btn{x:parent.width - 76px;width:72px;plain:true;text:"定位";fire=>{root.action("open-lyric-cache",i);}}
 }
 }
 }
 }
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
 Rectangle{
 T{x:0;y:0;height:50px;text:"主页";font-size:31px;font-weight:800;}
 if root.home-tools.length>0:Btn{x:parent.width - 155px;y:8px;width:150px;icon:"plugin";text:root.home-tools.length>1 ? "扩展" : root.home-tools[0].title;fire=>{root.widget("home","");}}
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
 if root.albums.length>0:EdgeScroll{
 edge:31px;content-y <=> root.home-scroll;
 x:0;y:58px;width:100%;height:parent.height - 58px;

 content-height:root.home-height + 225px + root.recent-height;
 T{x:0;y:0;height:42px;text:root.skin-heading;font-size:21px;font-weight:700;}
 for idx[i] in root.picks:Rectangle{
 property<Tile> a:root.albums[idx];
 property<bool> in-layout:i<root.home-cols;
 opacity:self.in-layout ? 1 : 0;
 animate opacity{duration:root.flow-shelf ? 200ms : 0ms;easing:ease-out;}
 visible:self.opacity>0.001;

 cache-rendering-hint:root.cache-covers;
 x:round(i*(root.home-tile + 18px)/1px)*1px;y:50px;width:root.home-tile;height:self.width;
 border-radius:root.skin-radius*1px;clip:true;background:#eeeef0;
 property<float> grow:featurehit.has-hover || play.has-hover ? 1.035 : 1;
 animate grow {duration:root.still ? 0ms : 270ms;easing:ease-out;}
 Art{width:100%;height:100%;transform-scale-x:parent.grow*100%;transform-scale-y:parent.grow*100%;pic:a.art;}
 Rectangle{background:@linear-gradient(180deg,#0000 30%,#00000018 52%,#000000ce 100%);}
 T{x:15px;y:parent.height - 63px;width:parent.width - 26px;height:30px;font-size:18px;font-weight:650;color:white;text:a.name;}
 T{x:15px;y:parent.height - 34px;width:parent.width - 26px;height:20px;font-size:13px;color:#ffffffdc;text:a.sub;}
 featurehit:=TouchArea{enabled:parent.in-layout;mouse-cursor:pointer;clicked=>{root.action("album",idx);}}
 featurehitsave:=TouchArea{x:10px;y:10px;width:32px;height:32px;mouse-cursor:pointer;accessible-role:button;accessible-label:"添加到播放列表";clicked=>{root.action("save-tile",idx);}
 Rectangle{background:#fffffff2;border-radius:16px;opacity:featurehit.has-hover || parent.has-hover ? 1 : 0;Icon{name:"plus";ink:#e92749;}}}
 play:=TouchArea{enabled:parent.in-layout;x:parent.width - 50px;y:12px;width:38px;height:38px;mouse-cursor:pointer;clicked=>{root.action("tile-play",idx);}
 Rectangle{opacity:featurehit.has-hover || play.has-hover ? 1 : 0;animate opacity{duration:160ms;}border-radius:19px;background:#ffffffda;Icon{name:"play";}}}
 }
 T{x:0;y:root.home-height + 77px;height:40px;text:"最近添加";font-size:21px;font-weight:700;}
 Btn{x:root.width - root.side - 166px;y:root.home-height + 81px;text:"查看全部";plain:true;fire=>{root.action("nav",0);}}
 Rectangle{x:0;y:root.home-height + 125px;width:100%;height:root.recent-height;clip:true;cache-rendering-hint:root.cache-covers;
 for a[i] in root.albums:Rectangle{
 // Separate row instances let a cover exit and enter concurrently.
 visible:i<ceil(root.grid-span)*2;
 x:0;y:0;width:100%;height:100%;
 for row in [0,1]:Rectangle{
 opacity:row==0 ? clamp(root.grid-span - i,0,1) : clamp(i + 1 - root.grid-span,0,1)*clamp(root.grid-span*2 - i,0,1);
 visible:self.opacity>0.001;
 x:(i - row*root.grid-span)*root.stride;
 y:row*(root.w + 67px);width:root.w;height:root.w + 54px;
 Art{x:0;y:0;width:root.w;height:root.w;pic:a.art;}
 T{x:0;y:root.w + 6px;height:20px;width:100%;text:a.name;font-weight:600;}
 T{x:0;y:root.w + 26px;height:20px;width:100%;text:a.sub;font-size:13px;color:#77777d;}
 recenthit:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("album",i);}}
 recenthitsave:=TouchArea{x:10px;y:10px;width:32px;height:32px;mouse-cursor:pointer;accessible-role:button;accessible-label:"添加到播放列表";clicked=>{root.action("save-tile",i);}
 Rectangle{background:#fffffff2;border-radius:16px;opacity:recenthit.has-hover || parent.has-hover ? 1 : 0;Icon{name:"plus";ink:#e92749;}}}
 }
 }
 }
 }
 }
 }

 Rectangle{visible:root.grid || root.table;height:parent.height - (root.chunks>1 ? 94px : 0px);y:0;
 property<length> offset:root.browser==11 ? 106px : 0px;
 if root.browser==11:Art{x:0;y:1px;width:163px;height:163px;pic:root.hero;}
 if root.browser==11:T{x:185px;y:58px;height:24px;width:parent.width - 200px;color:#ec264b;font-size:17px;text:root.detail-by;}
 if root.browser==11:Btn{x:parent.width - 94px;y:4px;icon:"back";text:"返回";plain:true;fire=>{root.action("back",0);}}
 property<bool> selecting:root.table && root.marks>0;
 property<length> toolbar:root.browser==11 ? 287px : self.selecting ? 340px : root.has-actions ? 358px : 250px;
 T{x:root.browser==11 ? 185px : 0px;y:root.browser==11 ? 11px : 0px;height:46px;width:parent.width - parent.toolbar - 16px;text:root.heading;font-size:28px;font-weight:800;letter-spacing:-0.7px;}
 T{x:root.browser==11 ? 186px : 1px;y:root.browser==11 ? 87px : 46px;height:21px;width:parent.width - (root.browser==11 ? 202px : 12px);text:parent.selecting ? "已选择 " + root.marks + " 首歌曲" : root.subtitle;font-size:13px;color:#777780;}
 if !self.selecting:Btn{x:root.browser==11 ? 185px : parent.width - parent.toolbar;y:root.browser==11 ? 129px : 13px;width:101px;text:"播放全部";icon:"play";sz:13px;accent:true;fire=>{root.action("all",0);}}
 if !self.selecting:Btn{x:root.browser==11 ? 295px : parent.width - parent.toolbar + 109px;y:root.browser==11 ? 129px : 13px;width:101px;text:"随机播放";icon:"shuffle";sz:15px;accent:true;fire=>{root.action("random",0);}}
 if root.has-actions && !self.selecting:Btn{x:parent.width - 140px;y:13px;width:105px;text:root.displaying-source ? "添加歌曲" : "添加文件夹";icon:"plus";sz:14px;fire=>{keys.focus();if root.displaying-source{root.action("pick-songs",root.collection);}else{root.action("folder",0);}}}
 if !self.selecting:Btn{x:root.browser==11 ? 403px : parent.width - 32px;y:root.browser==11 ? 129px : 13px;icon:"more";muted:true;fire=>{root.open-actions(self.absolute-position.x+self.width,self.absolute-position.y+37px,-1);}}
 if self.selecting:Btn{x:root.browser==11 ? 185px : parent.width - 332px;y:root.browser==11 ? 129px : 13px;width:90px;text:"取消选择";fire=>{root.action("unmark",0);}}
 if self.selecting:Btn{x:root.browser==11 ? 286px : parent.width - 232px;y:root.browser==11 ? 129px : 13px;width:106px;text:"加入列表…";fire=>{keys.focus();root.named("editor","marked");}}
 if self.selecting:Btn{x:root.browser==11 ? 402px : parent.width - 116px;y:root.browser==11 ? 129px : 13px;width:116px;text:"复制到…";icon:"folder";accent:true;fire=>{root.action("copy-selection",0);}}
 Rectangle{x:0;y:80px + parent.offset;width:100%;height:1px;background:#e7e7ea;}
 if root.chunks>1:Rectangle{x:0;y:parent.height - 36px;height:34px;width:100%;
 Btn{x:parent.width/2 - 160px;text:"上一页";plain:true;fire=>{root.action("chunk",-1);}}
 T{x:parent.width/2 - 59px;width:118px;text:(root.chunk+1)+"  /  "+root.chunks;horizontal-alignment:center;}
 Btn{x:parent.width/2 + 68px;text:"下一页";plain:true;fire=>{root.action("chunk",1);}}}
 Rectangle{visible:root.grid;x:0;y:101px;width:parent.width;height:parent.height - (root.chunks>1 ? 142px : 101px);
 gridview:=EdgeScroll{edge:31px;
 scrolled=>{let index=round(-self.content-y/(root.w + 73px));root.grid-anchor=index*root.columns + floor(root.columns/2);root.grid-residual=-self.content-y - index*(root.w + 73px);}
 x:0;y:0;height:100%;width:100%;content-height:102px + ceil(root.albums.length/root.columns)*(root.w + 73px);
 for a[i] in root.albums:Rectangle{
 x:round(mod(i,root.columns)*root.stride/1px)*1px;y:floor(i/root.columns)*(root.w + 73px);
 width:root.w;height:self.width + 64px;
 Art{x:0;y:0;width:parent.width;height:parent.width;pic:a.art;round:root.browser==10;}
 T{x:1px;y:parent.width + 7px;width:parent.width - 2px;height:20px;text:a.name;font-weight:600;font-size:14px;horizontal-alignment:root.browser==10 ? center : left;}
 T{x:1px;y:parent.width + 28px;width:parent.width - 2px;height:18px;text:a.sub;color:#848489;font-size:13px;horizontal-alignment:root.browser==10 ? center : left;}
 card:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("album",i);}}
 cardsave:=TouchArea{x:10px;y:10px;width:32px;height:32px;mouse-cursor:pointer;accessible-role:button;accessible-label:"添加到播放列表";clicked=>{root.action("save-tile",i);}
 Rectangle{background:#fffffff2;border-radius:16px;opacity:card.has-hover || parent.has-hover ? 1 : 0;Icon{name:"plus";ink:#e92749;}}}
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:160ms;}x:0;y:0;width:parent.width;height:parent.width;border-radius:root.browser==10 ? self.width/2 : 7px;background:#0000002b;}
 playhit:=TouchArea{x:parent.width - 50px;y:parent.width - 50px;width:42px;height:42px;mouse-cursor:pointer;
 Rectangle{opacity:card.has-hover || playhit.has-hover ? 1 : 0;animate opacity{duration:180ms;}width:36px;height:36px;border-radius:18px;background:#fffffff0;Icon{name:"play";ink:#ec264b;}}
 clicked=>{root.action("tile-play",i);}}
 }
 }
 }

 Rectangle{visible:root.table && root.songs.length>0;x:0;y:82px + parent.offset;width:100%;height:parent.height - parent.offset - (root.chunks>1 ? 120px : 82px);
 for k[i] in ["歌曲","艺人","专辑","时长"]:T{x:[root.marks>0 ? 83px : 56px,(parent.width - 14px) * 0.39,(parent.width - 14px) * 0.60,parent.width - 119px][i];y:0;height:36px;width:110px;font-size:12px;font-weight:600;color:#737378;text:k;}
 tableview:=EdgeScroll{edge:31px;property<float> last:root.scroll-test;changed last=>{self.content-y=-max(0px,self.content-height - self.height)*self.last;}x:0;y:38px;height:parent.height - 38px;width:100%;content-height:102px + root.songs.length*53px;
 for song[i] in root.songs:Rectangle{x:0;y:i*53px;width:root.width - root.side - 76px;height:53px;
 // Keep the three nearest rows at either end for smooth scrolling.
 // Off-screen artwork and text need no widgets until they approach the viewport.
 if self.y + tableview.content-y > -212px && self.y + tableview.content-y < tableview.height + 159px:Rectangle{
  property<length> inset:root.marks>0 ? 27px : 0px;
  Rectangle{x:0;y:1px;width:100%;height:parent.height - 2px;border-radius:9px;
   background:song.selected ? (hit.has-hover ? #e5e7ec : #eff0f4) : hit.has-hover ? #f2f2f6 : transparent;
   border-width:song.focused && !song.selected ? 1.2px : 0px;border-color:#a9a9b2;
   animate background {duration:root.still ? 0ms : 115ms;easing:ease-out;}
  }
  if !song.selected && !hit.has-hover:Rectangle{x:56px + parent.inset;y:parent.height - 0.8px;height:0.8px;width:parent.width - self.x - 12px;background:#ececf0;}
  Art{x:9px + parent.inset;width:36px;height:36px;pic:song.art;border-radius:6px;}
  if song.active:Rectangle{x:9px + parent.inset;width:36px;height:36px;border-radius:6px;background:#10101477;
   Icon{name:root.playing ? "vol" : "pause";width:16px;height:16px;ink:white;}
  }
  T{x:56px + parent.inset;width:parent.width * 0.39 - (song.words ? 92px : 66px) - parent.inset;text:song.title;color:song.active ? #df2146 : #202024;font-weight:song.active || song.selected ? 600 : 500;font-size:13px;}
  T{x:parent.width * 0.39;width:parent.width * 0.2;text:song.artist;color:#606068;font-size:13px;}
  T{x:parent.width * 0.6;width:parent.width * 0.4 - 122px;text:song.album;color:#68686d;font-size:13px;}
  T{x:parent.width - 105px;width:48px;text:song.sub;color:#737378;font-size:12px;}
  hit:=TouchArea{
   property<int> selection;
   mouse-cursor:pointer;
   pointer-event(e)=>{
    if e.kind==PointerEventKind.up && e.button==PointerEventButton.right {
      root.open-actions(self.absolute-position.x + self.mouse-x + 254px,self.absolute-position.y + self.mouse-y,song.idx);
    }
    if e.kind==PointerEventKind.down && e.button==PointerEventButton.left {
     self.selection=e.modifiers.shift ? 2 : e.modifiers.control || root.marks>0 ? 1 : 0;
     root.grabbed=song.id;root.track-dragging=false;
     root.drag-number=song.selected ? root.marks : 1;
    }
    if e.kind==PointerEventKind.cancel {root.end-track-drag();}
    if e.kind==PointerEventKind.up && e.button==PointerEventButton.left && root.grabbed==song.id {
     root.finish-track-drag(self.absolute-position.x + self.mouse-x,self.absolute-position.y + self.mouse-y);
    }
   }
   moved=>{
    if self.pressed && root.grabbed==song.id && (root.track-dragging || abs(self.mouse-x - self.pressed-x)>5px || abs(self.mouse-y - self.pressed-y)>5px) {
     root.move-track-drag(self.absolute-position.x + self.mouse-x,self.absolute-position.y + self.mouse-y);
    }
   }
   clicked=>{if !root.track-dragging { keys.focus();root.action(self.selection==2 ? "range" : self.selection==1 ? "mark" : "play",song.idx); }}
  }
  if root.marks>0:Tick{x:9px;checked:song.selected;}
 if song.words:Btn{x:parent.width*0.39 - 36px;icon:"lyrics";sz:15px;plain:song.active;muted:!song.active;
 fire=>{keys.focus();if !song.active{root.action("play",song.idx);}root.show-words=true;root.action("listen",0);}}
 Btn{x:parent.width - 64px;icon:"heart";sz:15px;plain:song.fav;muted:!song.fav;fire=>{root.action("like",song.idx);}}
 Btn{x:parent.width - 32px;icon:"more";muted:true;accessible-label:"歌曲操作";fire=>{root.open-actions(self.absolute-position.x+self.width,self.absolute-position.y+36px,song.idx);}}
 }
 }
 }
 }
 if (root.table && root.songs.length==0) || (root.grid && root.albums.length==0):Rectangle{x:0;y:108px;width:100%;height:parent.height - 110px;background:white;
 Icon{y:parent.height/2 - 96px;width:52px;height:52px;ink:#bbbcc1;name:"music";}
 T{y:parent.height/2 - 30px;height:28px;text:root.query!="" ? "没有符合条件的歌曲" : root.displaying-source ? "拖入歌曲，复制到此文件夹" : "这里还没有音乐";horizontal-alignment:center;font-size:18px;font-weight:700;}
 Btn{y:parent.height/2 + 16px;text:root.displaying-source ? "添加歌曲" : "添加音乐文件夹";width:150px;red:true;fire=>{if root.displaying-source{root.action("pick-songs",root.collection);}else{root.action("folder",0);}}}
 }
 }
 if root.preferences:Preferences{
  width:100%;height:100%;
  pane:root.browser;hz:root.display-hz;fps-limit:root.fps-limit;folder-count:root.sources.length;tracks:root.tracks;
  folders-collapsed:root.folders-collapsed;playlists-collapsed:root.playlists-collapsed;
  can-read:root.can-read;can-effect:root.can-effect;
  still:root.still;flow:root.flow;translation:root.translation;crisp:root.crisp;zoom:root.zoom;
  delay:root.delay;lyric-directory:root.lyric-directory;mode:root.mode;speed:root.speed;
  eq:root.eq;preset:root.preset;effects:root.effects;scripts:root.scripts;chosen:root.chosen;
  devices:root.devices;checking-outputs:root.checking-outputs;output-missing:root.output-missing;device:root.device;
  filter-addons(a,q,i)=>{root.filter-addons(a,q,i)}
  app-version:root.app-version;update-message:root.update-message;update-action:root.update-action;checking-update:root.checking-update;
  check-update=>{root.check-update();}
  addons:root.addons;market-open:root.market-open;addon-notice:root.addon-notice;installing:root.installing;removing <=> root.removing;
  manage(k,id,host)=>{root.manage(k,id,host);}
  action(k,n)=>{root.action(k,n);}
  named(k,s)=>{root.named(k,s);}
  sources=>{root.show-sources();}
 }
 }
 GlassPill{media-coverage:root.art-coverage;flat:root.flat-bar;visible:root.underlay;x:root.dock-x;y:root.dock-y;width:root.dock-w;
 Rectangle{border-radius:32px;clip:true;
 TouchArea{}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:12px;icon:root.mode-icon;bare:true;accessible-label:"播放顺序 · "+root.mode;fire=>{root.action("mode",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:48px;icon:"prev";sz:20px;fire=>{root.action("next",-1);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:85px;icon:root.playing ? "pause" : "play";sz:25px;fire=>{root.action("toggle",0);keys.focus();}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:122px;icon:"next";sz:20px;fire=>{root.action("next",1);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:158px;icon:"plus";accessible-label:"添加当前歌曲到播放列表";fire=>{root.action("save-now",0);}}
 Rectangle{x:201px;y:5px;width:parent.width - 449px;height:54px;border-radius:7px;clip:true;
 Art{x:0;y:6px;width:42px;height:42px;pic:root.cover;opacity:root.expansion>0.001 ? 0 : 1;}
 T{x:52px;y:2px;height:22px;width:parent.width - 94px;text:root.actual;font-size:14px;font-weight:650;color:root.over-art ? white : root.on-paper ? #0d0e12 : #15161b;}
 T{x:52px;y:22px;height:18px;width:parent.width - 94px;text:root.actual-sub;color:root.over-art ? #fffffff0 : root.on-paper ? #0d0e12d8 : #15161bd8;font-size:12px;font-weight:500;}
 TouchArea{x:0;y:0;width:parent.width - 32px;height:40px;mouse-cursor:pointer;clicked=>{root.action("listen",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 33px;y:5px;icon:"heart";plain:root.now-fav;muted:!root.now-fav;sz:16px;fire=>{root.action("like-now",0);}}
 Bar{light:root.over-art;x:52px;y:39px;width:parent.width - 64px;ratio:root.position;ink:#57575d;seek(v)=>{root.action("seek",round(v*1000));}}
 }
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 242px;icon:root.volume==0 ? "mute" : "vol";accessible-label:root.volume==0 ? "取消静音" : "静音";sz:16px;muted:true;fire=>{root.action("mute",0);}}
 Bar{light:root.over-art;x:parent.width - 207px;width:80px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 114px;icon:"lyrics";plain:root.page==2;fire=>{root.action("listen",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 79px;icon:"queue";plain:root.panel;fire=>{root.action("panel",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 44px;icon:"mini";fire=>{root.action("page",4);}}
 }
 }
 if root.page==2 || root.expansion>0.0001:Rectangle{
 clip:true;
 TouchArea{}
 if root.field.width>0:Image{source:root.field;image-fit:fill;width:100%;height:100%;opacity:root.blend;}
 if root.field.width==0:Rectangle{background:#333336;opacity:root.blend;}
 if root.panel:TouchArea{clicked=>{root.panel=false;}}
 if root.has-lyrics:Rectangle{
  // Each cue already has a tight coverage mask. Share the easing clock
  // and fade the masks directly instead of flattening the whole column.
  property<float> reveal:root.lyrics-visible ? root.expansion : 0;
  x:parent.width*0.50 + 2px + 18px*(1 - self.reveal);y:0;width:root.text-w;height:100%;
  visible:self.reveal>0.001;
  animate reveal{duration:root.still ? 0ms : 215ms;easing:ease-out;}
  for line in root.verses:Image{opacity:parent.reveal;x:parent.width * line.left;y:parent.height * line.top;width:parent.width * line.span;height:parent.height * line.extent;source:line.pic;colorize:root.flat-bar ? transparent : white;image-fit:fill;}
  TouchArea{enabled:root.lyrics-visible;mouse-cursor:pointer;
    changed has-hover=>{if !self.has-hover{root.reader("leave",0);}}
    moved=>{root.reader("move",self.mouse-y/1px);}
    clicked=>{root.reader("click",self.mouse-y/1px);}
    scroll-event(e)=>{root.reader("scroll",e.delta-y/1px);return accept;}
  }
 }
 Rectangle{
 x:root.center-x*root.expansion + (root.dock-x + 222px)*(1 - root.expansion) - self.width/2;
 y:root.artwork-y*root.expansion + (root.dock-y + 32px)*(1 - root.expansion) - self.height/2;
 property<float> strength:root.playing ? 1 : 0.732;
 animate strength{duration:root.still ? 0ms : 480ms;easing:cubic-bezier(0.21,0.84,0.17,1);}
 width:root.deck-w*self.strength*root.expansion + 42px*(1 - root.expansion);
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
 fire=>{root.panel=false;root.song-menu=true;}}
 Rail{x:0;y:parent.height*0.384 - self.height/2;width:100%;size:clamp(5px,root.height*0.008,10px);ratio:root.position;elapsed:root.elapsed;rest:root.rest;seconds:root.duration-s;
 seek(v)=>{root.action("seek",round(v*1000));}}
 for control[i] in [root.mode-icon,"prev",root.playing ? "pause" : "play","next","plus"]:Transport{
  x:parent.width*[0.035,0.26,0.5,0.74,0.965][i] - self.width/2;y:parent.height*0.71 - self.height/2;
  icon:control;bare:i==0;
  dim:i==4;size:clamp(24px,root.deck-w*0.094,48px)*(i==0 || i==4 ? 0.52 : 1);
  width:self.size + 20px;height:self.width;
  fire=>{root.action(["mode","next","toggle","next","save-now"][i],i==1 ? -1 : 1);}
 }
 }
 corner:=TouchArea{x:0;y:0;width:root.chrome ? 256px : 195px;height:93px;}
 deck-grip:=TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}visible:root.chrome;x:6px;y:6px;height:42px;width:parent.width - 12px;zoom=>{root.zoom-window();}}
 // Backdrop filters sample layers below them even when their opacity is
 // animated. End the lens before revealing the stationary sidebar logo.
 GlassControl{visible:!root.underlay;flat:root.flat-bar;x:root.chrome ? 87px : 16px;y:root.chrome ? 9px : 15px;width:132px;height:42px;opacity:(root.full-screen ? root.hover-zone==1 : (!root.darken || corner.has-hover || deck-grip.hovering || backbtn.over || expandbtn.over || minibtn.over)) ? root.expansion : 0;
 animate opacity {duration:root.still ? 0ms : 220ms;easing:ease-out;}
 backbtn:=Transport{x:3px;icon:"back";fire=>{root.action("listen",0);}}
 expandbtn:=Transport{x:45px;icon:"expand";size:17px;fire=>{root.action("full",0);}}
 minibtn:=Transport{x:87px;icon:"mini";size:18px;fire=>{root.action("page",4);}}
 }
 // The trailing button stays anchored while the rail expands toward the
 // centre. Keep the 42px target stable even as the thumb changes size.
 volume-pill:=GlassControl{flat:root.flat-bar;x:parent.width - self.width - 14px;y:root.chrome ? 9px : 15px;
 opacity:(!root.full-screen || root.hover-zone==2) ? root.expansion : 0;
 animate opacity{duration:root.still ? 0ms : 190ms;easing:ease-out;}
 width:root.volume-menu ? 196px : 46px;height:42px;
 animate width{duration:root.still ? 0ms : 220ms;easing:cubic-bezier(0.21,0.78,0.22,1);}
 TouchArea{}
 if root.volume-menu && volume-pill.width>66px:Rail{x:18px;width:max(1px,parent.width - 64px);ratio:root.volume;size:6px;mini:true;seek(v)=>{root.action("volume",round(v*100));}}
 Transport{x:parent.width - 44px;icon:root.volume==0 ? "mute" : "vol";inset:3px;size:18px;accessible-label:root.volume-menu ? "收起音量" : "展开音量";fire=>{root.volume-menu=!root.volume-menu;}}
 }
 GlassControl{flat:root.flat-bar;opacity:(!root.full-screen || root.hover-zone==3) ? root.expansion : 0;
 animate opacity{duration:root.still ? 0ms : 190ms;easing:ease-out;}
 x:parent.width - self.width - 14px;y:parent.height - 56px;width:!root.can-read ? 48px : root.has-translation && !root.panel && root.show-words ? 132px : 90px;
 animate width{duration:root.still ? 0ms : 195ms;easing:ease-out;}height:44px;
 if root.has-translation && !root.panel && root.show-words:Transport{x:3px;inset:3px;icon:"translate";selected:root.translation;fire=>{root.action("translation",0);}}
 Transport{x:root.can-read ? parent.width - 87px : 3px;inset:3px;icon:"queue";selected:root.panel;fire=>{root.action("panel",0);}}
 if root.can-read:Transport{x:parent.width - 45px;inset:3px;icon:root.has-lyrics ? "lyrics" : "plus";selected:root.show-words && root.has-lyrics && !root.panel;fire=>{root.toggle-words();}}
 }
 if !root.full-screen && !root.can-read:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:154px;text:"获取歌词插件";icon:"plugin";white:true;plain:true;fire=>{root.action("page",15);}}
 if !root.full-screen && root.can-read && !root.has-lyrics && !root.matching:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:158px;text:"选择本地歌词";icon:"plus";white:true;plain:true;fire=>{root.action("attach",0);}}
 if !root.full-screen && root.can-read && !root.has-lyrics:T{x:root.center-x - self.width/2;y:parent.height*0.897;height:25px;width:root.deck-w;text:root.sheet-note;horizontal-alignment:center;font-size:13px;color:#ffffffb8;opacity:root.expansion;}
 if root.song-menu:TouchArea{clicked=>{root.song-menu=false;}}
 if root.show-sheet>0:Rectangle{
   width:root.menu-width*(0.62 + root.show-sheet*0.38);height:root.menu-height*(0.31 + root.show-sheet*0.69);
   x:root.menu-x;y:root.menu-y + (1 - root.show-sheet)*(root.meta-y - root.menu-y);
   opacity:min(1,root.show-sheet*1.6);
   border-radius:32px;backdrop-blur:16px;background:#17152476;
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
     Btn{x:18px;y:root.can-read ? 411px : 146px;width:root.menu-width - 36px;white:true;plain:true;icon:"plus";text:"添加到播放列表…";fire=>{root.song-menu=false;root.action("save-now",0);}}
     if root.widgets-player:Btn{x:18px;y:root.can-read ? 457px : 192px;width:root.menu-width - 36px;white:true;plain:true;icon:"plugin";text:"界面扩展";fire=>{root.song-menu=false;root.widget("player","");}}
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
 // The queue replaces lyrics in the player. Only a floating queue over
 // the library needs a second surface and backdrop filtering.
 if !queue-card.night:Rectangle {
  backdrop-blur:root.flat-bar ? 0px : 16px;background:root.flat-bar ? #f6f6f8 : #f6f6f8a2;
  border-radius:26px;border-color:#dddde2;border-width:0.65px;
  drop-shadow-blur:24px;drop-shadow-color:#00000025;drop-shadow-offset-y:6px;
 }
 TouchArea{}
 T{x:21px;y:14px;height:36px;text:"播放队列";font-size:20px;font-weight:700;color:queue-card.night ? white : #202023;}
 Btn{x:parent.width - 152px;y:16px;text:"管理队列";plain:true;white:queue-card.night;fire=>{root.panel=false;root.named("list","播放队列");}}
 Btn{x:parent.width - 50px;y:16px;icon:"close";white:queue-card.night;fire=>{root.panel=false;}}
 if root.queue-count>0:Btn{x:parent.width - 124px;y:43px;width:106px;text:"全部加入…";plain:true;white:queue-card.night;fire=>{root.action("save-queue",0);}}
 T{x:22px;y:51px;width:parent.width - 146px;height:22px;text:root.queue-count==0 ? "播放歌曲后会显示在这里" : (root.playing ? "正在播放" : "已暂停")+"   ·   "+(root.cursor+1)+" / "+root.queue-count;color:queue-card.night ? #ffffffc8 : #727277;font-size:13px;}
 if queue-card.night:Rectangle{x:20px;y:77px;height:1px;width:parent.width - 46px;background:#ffffff30;}
 queue-scroll:=EdgeScroll{edge:12px;dark:queue-card.night;x:12px;y:86px;width:parent.width - 24px;height:parent.height - 104px;content-height:root.queue-count*58px;
 scrolled=>{root.queue-window();}
 for entry[i] in root.upcoming:Rectangle{
 property<int> pos:root.queue-first + i;
 property<bool> current:self.pos==root.cursor;
 x:0;y:self.pos*58px;width:root.q-width - 40px;height:55px;border-radius:13px;
 background:self.current ? (queue-card.night ? #ffffff29 : #27284610) : q.has-hover ? (queue-card.night ? #ffffff12 : #00000009) : transparent;
 animate background{duration:140ms;}
 Art{x:8px;width:39px;height:39px;pic:entry.art;border-radius:6px;}
 T{x:58px;y:6px;width:parent.width - 129px;height:23px;text:entry.name;font-weight:600;color:queue-card.night ? white : #1e1e20;}
 T{x:58px;y:28px;width:parent.width - 129px;height:20px;text:entry.sub;font-size:12px;color:queue-card.night ? #ffffffc8 : #77777b;}
 Rectangle{visible:queue-card.night && !parent.current && parent.pos + 1 < root.queue-count && parent.pos + 1 != root.cursor;x:58px;y:54px;width:parent.width - 64px;height:1px;background:#ffffff23;}
 if self.current || q.has-hover:Icon{x:parent.width - 28px;width:15px;height:15px;name:parent.current && root.playing && !q.has-hover ? "vol" : "play";ink:queue-card.night ? white : #eb3154;}
 q:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("queued",parent.pos);}}
 Btn{x:parent.width - 68px;y:11px;icon:"plus";accessible-label:"添加到播放列表";plain:true;white:queue-card.night;fire=>{root.action("save-slot",parent.pos);}}
 }
 }
 }
if page==4:Rectangle{
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;}
 Rectangle{background:#ffffffca;}
 Art{x:16px;y:root.chrome ? 41px : (parent.height - self.height)/2;width:root.chrome ? min(98px,parent.height - 54px) : 98px;height:self.width;pic:root.cover;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;width:parent.width - 92px;height:54px;zoom=>{root.zoom-window();}}
 T{x:130px;y:12px;height:25px;width:parent.width - 218px;text:root.actual;font-size:16px;font-weight:700;}
 T{x:130px;y:39px;height:31px;width:parent.width - (root.mini-secondary!="" ? 193px : 158px);
   text:root.mini-caption;
   color:#303036;font-size:18px;font-weight:root.mini-line=="" ? 400 : 500;}
 if root.mini-secondary!="":Btn{x:parent.width - 58px;y:40px;width:36px;height:29px;plain:true;bare:true;
  text:root.mini-translated ? "译" : "原";accessible-label:root.mini-translated ? "显示原文" : "显示译文";
  fire=>{root.mini-translated=!root.mini-translated;}}
 Bar{x:130px;y:76px;width:parent.width - 158px;ratio:root.position;seek(v)=>{root.action("seek",round(v*1000));}}
 Btn{x:parent.width - 82px;y:10px;icon:"pin";bare:true;accent:root.mini-pinned;accessible-label:root.mini-pinned ? "取消置顶" : "窗口置顶";fire=>{root.mini-pinned=!root.mini-pinned;}}
 Btn{x:parent.width - 44px;y:10px;accessible-label:"还原窗口";icon:"mini";fire=>{root.action("restore",0);}}
 for k[i] in ["prev",root.playing ? "pause" : "play","next"]:Btn{x:128px + i*45px;y:parent.height - 45px;icon:k;fire=>{root.action(i==1 ? "toggle" : "next",i - 1);}}
 Btn{x:263px;y:parent.height - 45px;icon:root.mode-icon;bare:true;accessible-label:"播放顺序 · "+root.mode;fire=>{root.action("mode",0);}}
 Btn{x:308px;y:parent.height - 45px;icon:"plus";accessible-label:"添加到播放列表";fire=>{root.action("restore",0);root.action("save-now",0);}}
 Btn{x:parent.width - 178px;y:parent.height - 44px;icon:root.volume==0 ? "mute" : "vol";accessible-label:root.volume==0 ? "取消静音" : "静音";sz:16px;muted:true;fire=>{root.action("mute",0);}}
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
 if root.create:Rectangle{
  opacity:root.modal;background:#16162233;
  TouchArea{clicked=>{root.create=false;keys.focus();}}
  list-editor:=Rectangle{
   property<bool> deleting:root.editor=="delete";
   property<bool> adding:root.editor=="save" || root.editor=="batch" || root.editor=="marked";
   property<length> choices:!self.adding || root.editable-lists.length==0 ? 0px : 39px + min(4,root.editable-lists.length)*36px;
   width:424px;height:(self.deleting ? 194px : 218px) + self.choices;
   y:(parent.height - self.height)/2 + (1 - root.modal)*14px;
   border-radius:22px;background:#fafafcf5;backdrop-blur:16px;border-color:#ffffffc8;border-width:0.8px;
   drop-shadow-color:#14142436;drop-shadow-blur:32px;drop-shadow-offset-y:12px;
   TouchArea{}
   T{x:25px;y:20px;width:parent.width - 50px;height:30px;font-size:19px;font-weight:650;
     text:parent.deleting ? "删除播放列表？" : root.editor=="rename" ? "重命名播放列表" : root.editor=="smart" ? "新建智能播放列表" : parent.adding ? "添加到播放列表" : "新建播放列表";}
   if self.deleting:T{x:25px;y:59px;height:58px;width:parent.width - 50px;wrap:word-wrap;
     text:"只删除「"+root.group+"」这个列表。资料库和磁盘中的歌曲都会保留。";color:#54545a;}
   if !self.deleting:Rectangle{
    x:24px;y:54px;width:376px;height:92px + parent.choices;
    T{y:0px;height:23px;width:100%;color:#6c6c74;font-size:13px;
     text:list-editor.adding ? root.playlist-source : root.editor=="smart" ? "筛选条件  "+root.query : root.editor=="rename" ? root.group : "给播放列表取个名字";}
    editor-field:=Field{x:0px;y:35px;height:36px;width:100%;
        hint:list-editor.adding ? "输入新名称，或选择下方的列表" : "播放列表名称";
        text <=> root.target;
        edited(text)=>{root.form-error="";}
        dismiss=>{root.create=false;keys.focus();}
        accepted=>{root.submit-list();}
    }
    init=>{editor-field.begin();}
    if root.form-error!="":T{y:73px;height:21px;color:#bf223c;font-size:12px;text:root.form-error;}
    if parent.choices>0px:Rectangle{x:0px;y:95px;width:100%;height:list-editor.choices;
        T{y:0px;height:22px;text:"已有播放列表";color:#72727b;font-size:12px;font-weight:600;}
        EdgeScroll{x:0px;y:26px;width:100%;height:parent.height - 26px;content-height:root.editable-lists.length*36px;
            for list[i] in root.editable-lists:Rectangle{x:0px;y:i*36px;width:356px;height:35px;border-radius:9px;
                background:pick.has-hover || root.target==list ? #e8e8ee : transparent;
                Icon{x:9px;name:"list";ink:#db294b;}
                T{x:39px;width:parent.width - 72px;text:list;}
                if root.target==list:Icon{x:parent.width - 27px;name:"check";ink:#dc2a48;}
                pick:=TouchArea{mouse-cursor:pointer;clicked=>{root.target=list;root.form-error="";}}
            }
        }
    }
   }
   Btn{x:206px;y:parent.height - 55px;text:"取消";fire=>{root.create=false;keys.focus();}}
   Btn{x:307px;y:parent.height - 55px;text:parent.deleting ? "删除列表" : root.editor=="rename" ? "完成" : parent.adding ? "添加" : "创建";
      red:true;fire=>{root.submit-list();}}
  }
 }
 if root.drawer:Rectangle{
  opacity:root.modal;
  TouchArea{clicked=>{root.drawer=false;keys.focus();}}
  Rectangle{
   width:264px;height:55px + root.command-items.length*37px;
   x:clamp(root.command-x - self.width,12px,root.width - self.width - 12px);
   y:clamp(root.command-y,14px,root.height - self.height - 14px) + (1 - root.modal)*6px;
   border-radius:21px;backdrop-blur:17px;background:#f9f9fbd5;border-width:0.75px;border-color:#ffffffbd;
   drop-shadow-blur:25px;drop-shadow-color:#0a0a2034;drop-shadow-offset-y:8px;
   TouchArea{}
   T{x:18px;y:11px;height:24px;width:parent.width - 35px;font-size:13px;font-weight:600;color:#686871;text:root.menu-title;}
   Rectangle{x:14px;y:39px;width:parent.width - 28px;height:1px;background:#13132616;}
   for item[i] in root.command-items:Rectangle{
    x:7px;y:45px + i*37px;width:parent.width - 14px;height:35px;border-radius:11px;
    property<bool> danger:item.key=="delete" || item.key=="remove" || item.key=="unqueue";
    accessible-role:button;accessible-label:item.label;accessible-action-default=>{root.run-command(item.key);}
    background:option.pressed ? #1616251c : option.has-hover || root.menu-cursor==i ? #1616250f : transparent;
    if item.split && i>0:Rectangle{x:7px;y:-2px;width:parent.width - 14px;height:1px;background:#15152913;}
    Icon{x:11px;name:item.icon;ink:parent.danger ? #dc2547 : #34343b;width:17px;height:17px;}
    T{x:41px;width:parent.width - 53px;text:item.label;color:parent.danger ? #d81f41 : #1d1d25;font-size:14px;}
    option:=TouchArea{mouse-cursor:pointer;moved=>{root.menu-cursor=-1;}clicked=>{root.run-command(item.key);}}
   }
  }
 }
 if root.widget-key!="":Rectangle{
  background:#0d0b1a45;TouchArea{clicked=>{root.widget-key="";}}
  Rectangle{width:root.widget-page ? min(940px,root.width - 68px) : 478px;height:root.widget-page ? root.height - 70px : min(root.height - 48px,258px + root.widget-rows.length*36px + (root.widget-choices.length>1 ? 43px : 0px));
   border-radius:24px;backdrop-blur:16px;background:#fffffff3;border-width:1px;border-color:#ffffffda;drop-shadow-blur:32px;drop-shadow-color:#16102142;drop-shadow-offset-y:10px;
   TouchArea{}
   Icon{x:26px;y:23px;width:19px;height:19px;ink:#e62b4d;name:"plugin";}
   T{x:54px;y:18px;height:30px;width:300px;text:"界面扩展";font-size:13px;font-weight:600;color:#d82649;}
   Btn{x:parent.width - 53px;y:17px;icon:"close";fire=>{root.widget-key="";}}
   if root.widget-choices.length>1:ScrollView{x:23px;y:54px;width:parent.width - 46px;height:42px;content-width:root.widget-choices.length*145px;vertical-scrollbar-policy:always-off;
    for which[i] in root.widget-choices:Btn{x:i*145px;y:0;width:136px;chosen:which.key==root.widget-key;text:which.title;fire=>{root.widget(root.widget-target,which.key);}}
   }
   EdgeScroll{x:26px;y:root.widget-choices.length>1 ? 104px : 61px;width:parent.width - 52px;height:parent.height - self.y - 80px;content-height:96px + root.widget-lines*92px + root.widget-rows.length*36px;
    T{x:0;y:0;height:36px;width:100%;font-size:22px;font-weight:700;text:root.widget-title;}
    T{x:0;y:41px;height:50px;vertical-alignment:top;width:100%;color:#676770;wrap:word-wrap;text:root.widget-summary;}
    for block in root.widget-blocks:Rectangle{
     x:parent.width*block.col/12;y:86px + block.line*92px;width:max(1px,parent.width*block.span/12 - 10px);height:82px;border-radius:15px;background:Skin.accent.transparentize(94%);clip:true;
     T{x:16px;y:9px;width:parent.width - 28px;height:24px;color:#6d6879;font-size:13px;text:block.kind=="volume" ? "音量" : block.kind=="progress" ? "播放进度" : block.label;}
     if block.kind=="metric" || block.kind=="text":T{x:16px;y:33px;width:parent.width - 28px;height:40px;font-size:block.kind=="metric" ? 22px : 14px;font-weight:block.kind=="metric" ? 700 : 500;text:block.value;}
     if block.kind=="volume" || block.kind=="progress":Bar{x:19px;y:43px;width:max(1px,parent.width - 38px);ink:Skin.accent;ratio:block.kind=="volume" ? root.volume : root.position;
      seek(v)=>{if block.kind=="volume"{root.action("volume",round(v*100));}else{root.action("seek",round(v*1000));}}}
    }
    for row[i] in root.widget-rows:Rectangle{x:0;y:96px + root.widget-lines*92px + i*36px;height:36px;width:100%;
     Rectangle{y:0;height:1px;background:#dcdce080;}
     T{x:0;width:107px;color:#74747a;text:row.label;}
     T{x:118px;width:parent.width - 118px;horizontal-alignment:right;font-weight:600;text:row.value;}
    }
   }
   ScrollView{x:24px;y:parent.height - 62px;height:54px;width:parent.width - 48px;content-width:root.widget-actions.length*142px;vertical-scrollbar-policy:always-off;
    for action[i] in root.widget-actions:Btn{x:i*142px;y:3px;width:136px;red:i==0;text:action;fire=>{root.choose-widget(i);}}
   }
  }
 }
 if root.track-dragging:Rectangle{
  x:clamp(root.track-x + 12px,6px,root.width - self.width - 6px);y:clamp(root.track-y + 12px,6px,root.height - 46px);
  width:root.track-target>=0 ? 184px : 118px;height:36px;
  border-radius:18px;backdrop-blur:9px;background:#ffffffc7;border-width:0.8px;border-color:#fff9;
  drop-shadow-color:#15152b29;drop-shadow-blur:12px;drop-shadow-offset-y:4px;
  Icon{x:12px;name:"plus";width:15px;height:15px;ink:#228958;}
  T{x:32px;width:parent.width - 42px;text:root.track-target>=0 ? "复制到 " + root.sources[root.track-target].name : root.drag-number + " 首歌曲";font-size:13px;font-weight:600;}
 }
 if root.drop-folder>=-1 && root.underlay:Rectangle{
  x:root.side + 18px;y:18px;width:parent.width - root.side - 36px;height:parent.height - 36px;
  border-radius:18px;background:#ffffffbd;border-width:2px;border-color:#ef3156;
  Rectangle{width:min(parent.width - 42px,462px);height:144px;border-radius:22px;background:#fffffff7;drop-shadow-color:#2521301c;drop-shadow-blur:23px;drop-shadow-offset-y:8px;
   Icon{y:22px;width:34px;height:34px;name:"folder";ink:#e9244a;}
   T{x:18px;y:62px;height:30px;width:parent.width - 36px;horizontal-alignment:center;text:root.drop-folder>=0 ? "复制到「" + root.sources[root.drop-folder].name + "」" : "松开后选择目标文件夹";font-size:19px;font-weight:700;}
   T{y:94px;height:24px;horizontal-alignment:center;text:"原文件会保留在原处";font-size:13px;color:#787880;}
  }
 }
 if root.source-dialog!=0:Rectangle{
  opacity:root.modal;background:#1919213b;
  TouchArea{clicked=>{root.action("cancel-source",0);}}
  if root.source-dialog==1 || root.source-dialog==2:Rectangle{
   property<bool> choose:root.source-dialog==2;
   width:596px;height:min(root.height - 110px,176px + max(1,root.sources.length)*64px);
   y:(parent.height - self.height)/2 + (1 - root.modal)*20px;
   border-radius:19px;background:#fdfdfe;drop-shadow-blur:32px;drop-shadow-color:#16102140;drop-shadow-offset-y:12px;
   TouchArea{}
   T{x:26px;y:18px;width:parent.width - 78px;height:34px;text:parent.choose ? "复制 " + root.copy-count + " 首歌曲到…" : "音乐文件夹";font-size:21px;font-weight:700;}
   Btn{x:parent.width - 52px;y:19px;icon:"close";fire=>{root.action("cancel-source",0);}}
   T{x:26px;y:55px;height:24px;width:parent.width - 52px;font-size:13px;color:#727279;text:parent.choose ? "保留原文件，同名的不同歌曲会自动另存。" : "每个文件夹对应一个集合，全部歌曲会汇总所有集合。";}
   if root.sources.length==0:T{y:98px;height:38px;horizontal-alignment:center;color:#7b7b83;text:"尚未添加音乐文件夹";}
   EdgeScroll{x:18px;y:90px;height:parent.height - 158px;width:parent.width - 36px;content-height:root.sources.length*64px;
    for item[i] in root.sources:Rectangle{x:0;y:i*64px;height:62px;width:549px;border-radius:11px;background:open-folder.has-hover ? #efeff3 : root.collection==i && root.source-dialog==1 ? #ededf2 : transparent;
     Icon{x:11px;name:"folder";width:23px;height:23px;ink:#e9244b;}
     T{x:48px;y:9px;height:22px;width:parent.width - 222px;text:item.name + "   ·   " + item.count + " 首";font-size:14px;font-weight:600;}
     T{x:48px;y:32px;height:20px;width:parent.width - 221px;text:item.path;color:#7d7d84;font-size:12px;}
     open-folder:=TouchArea{mouse-cursor:pointer;clicked=>{if root.source-dialog==2{root.action("destination",i);}else{root.source-dialog=0;root.action("collection",i);}}}
     if root.source-dialog==1:Btn{x:parent.width - 170px;width:90px;text:"添加歌曲";plain:true;fire=>{root.source-dialog=0;root.action("pick-songs",i);}}
     if root.source-dialog==1:Btn{x:parent.width - 76px;width:68px;text:"移除";fire=>{root.remove-source(item.name,item.path);}}
     if root.source-dialog==2:Btn{x:parent.width - 92px;width:84px;text:"复制到此";plain:true;fire=>{root.action("destination",i);}}
    }
   }
   if root.source-dialog==1:Btn{x:21px;y:parent.height - 56px;width:105px;text:"重新扫描";plain:true;fire=>{root.source-dialog=0;root.action("scan",0);}}
   if root.source-dialog==1:Btn{x:parent.width - 160px;y:parent.height - 56px;width:135px;text:"添加文件夹";icon:"plus";red:true;fire=>{root.source-dialog=0;root.action("folder",0);}}
   if root.source-dialog==2:Btn{x:parent.width - 117px;y:parent.height - 56px;text:"取消";fire=>{root.action("cancel-source",0);}}
  }
  if root.source-dialog==3:Rectangle{
   width:458px;height:222px;border-radius:19px;background:white;drop-shadow-blur:30px;drop-shadow-color:#16102136;drop-shadow-offset-y:10px;
   TouchArea{}
   T{x:25px;y:22px;height:33px;width:parent.width - 50px;font-weight:700;font-size:19px;text:"移除「" + root.detach-name + "」？";}
   T{x:25px;y:56px;height:23px;width:parent.width - 50px;color:#818188;font-size:13px;text:root.detach-path;}
   T{x:25px;y:86px;height:54px;width:parent.width - 50px;wrap:word-wrap;color:#45454b;text:"只从播放器移除这个集合。磁盘上的歌曲、封面和歌词都会保留，之后可以重新添加。";}
   Btn{x:209px;y:165px;text:"取消";fire=>{root.source-dialog=1;}}
   Btn{x:311px;y:165px;width:122px;text:"移除集合";red:true;fire=>{root.source-dialog=0;root.named("detach",root.detach-path);}}
  }
 }
 if root.chrome:WindowLights {
  x:13px; y:root.page==4 ? 9px : 17px;
  focused:root.window-focused; zoomed:root.maximized; mini:root.page==4; reduced:root.still;
  dismiss=>{root.close();} minimize=>{root.action("minimize",0);} zoom=>{root.zoom-window();}
 }
}
}
