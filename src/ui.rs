slint::slint! {
#[edition = "1.19"]
import { WindowLights, TitleStrip } from "window.slint";
export { Skin } from "controls.slint";
import { Skin, T, Icon, Btn, GlassPill, ListSurface, Sheet } from "controls.slint";
import { Preferences, SettingsSidebar, OutputChoice, Addon, OwnerChoice } from "preferences.slint";
export { OwnerChoice, OwnerOption } from "preferences.slint";
import { EdgeScroll } from "edge-scroll.slint";
import { CoverWall, WallCell, WallPose, WallGesture } from "cover-wall.slint";
export { WallCell, WallPose, WallGesture } from "cover-wall.slint";
import { Palette, ScrollView } from "std-widgets.slint";
import { Tick, Disclosure, Nav, Field, Bar, Art, Transport, GlassControl, TrackLabel, Rail } from "player-controls.slint";

export struct CacheOption {label:string,key:string}
export struct CachedLyric {name:string,title:string,retry:bool,index:int,origin:string,managed:bool,legacy:bool}
export struct VerseImage {pic:image,left:float,top:float,span:float,extent:float}
export struct NavigationRow {route:int,title:string,icon:string,widget:string}
export struct Widget {key:string,title:string,badge:string}
import { PluginGrid, UiBlock, LiveTrack } from "plugin-grid.slint";
export { UiBlock } from "plugin-grid.slint";
export struct FieldValue {label:string,value:string}
export struct Access {host:string,sources:string,allowed:bool}
export struct MenuEntry {key:string,label:string,icon:string,split:bool}
export struct MusicFolder { name:string, label:string, path:string, count:int }
export struct TrackColumn { field:string, title:string, badge:bool }
export struct Row { id:int, num:string, file-type:string, plays:int, title:string, artist:string, sub:string, idx:int, selected:bool, focused:bool, art:image, album:string, active:bool, fav:bool, words:bool }
export struct Tile { name:string, sub:string, art:image, tint:color, index:int }
export struct SourceLink {mount:string, key:string, title:string, icon:string, section:bool, create:bool, rename:bool, delete:bool, unsubscribe:bool, retry:bool}
import { SourceItem, SourceTable } from "source-table.slint";
export { SourceItem } from "source-table.slint";
component LibraryText inherits T { color:Skin.ink; }
component SideText inherits T { color:Skin.side-ink; }
export component Studio inherits Window {
 // Standard widgets (including AboutSlint) follow the canvas, independently
 // of the system theme or a separately styled navigation sidebar.
 property<ColorScheme> app-scheme:Skin.dark ? ColorScheme.dark : ColorScheme.light;
 init=>{Palette.color-scheme=root.app-scheme;}
 changed app-scheme=>{Palette.color-scheme=root.app-scheme;}
 in property<bool> has-providers;
 in property<[SourceLink]> source-links;
 in property<string> source-mount;
 in property<string> source-key;
 in property<string> source-playing;
 in property<bool> source-nested;
 property<length> nav-step:33px;
 property<length> online-height:root.source-links.length * root.nav-step;
 property<bool> connect-link:root.has-providers && root.source-links.length==0;
 in property<bool> source-open;
 in property<bool> source-busy;
 in property<bool> source-auth;
 in property<bool> source-more;
 in property<int> source-offset;
 in property<SourceLink> source-actions;
 in property<bool> source-prev;
 in property<bool> source-connected;
 in property<string> source-title;
 in property<string> source-note;
 in property<string> source-quality;
 in property<string> source-question;
 in property<bool> source-input;
 in property<image> source-code;
 in property<[SourceItem]> source-items;
 callback source-command(string,int,string);
 in property<string> ui-font;
 default-font-family:root.plugin-font=="" ? root.ui-font : root.plugin-font;
 title:"Side B";icon:@image-url("icons/app.svg");preferred-width:1180px;preferred-height:758px;
 property<length> mini-header-center:22px;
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
 resize-border-width:root.page!=4 && root.custom-frame && !root.full-screen && !root.maximized ? 10px : 0px;
 out property<bool> native-caption:root.chrome && !root.drawer && !root.create && root.source-dialog==0 && root.inspector=="";
 property<bool> chrome:root.custom-frame && !root.full-screen;
 function zoom-window() { if root.page==4 {root.action("restore",0);} else if !root.full-screen {root.maximized=!root.maximized;} }
 in property<float> probe-scroll;
 property<float> scroll-test:root.probe-scroll;
 animate scroll-test{duration:1320ms;easing:ease-in-out;}
 in property<[Row]> songs;
 in property<[Tile]> albums;
 in-out property<bool> wall-mode;
 in property<bool> home-has-music;
 out property<bool> wall-active:root.browser==12 && root.home-has-music && root.wall-mode;
 property<bool> wall-chrome:root.wall-active && root.page==12 && root.chrome;
 out property<length> wall-tools-inset:root.home-tools.length>0 ? 104px : 66px;
 out property<length> wall-width:root.width;
 out property<length> wall-height:root.height;
 changed wall-active=>{root.refract();}
 in property<[WallCell]> wall-cells;
 // Translation changes every pan frame. Keep it separate from the
 // scale and gap bindings shared by every sleeve.
 in property<float> wall-x;
 in property<float> wall-y;
 in property<float> wall-unit;
 in property<float> wall-seam;
 in property<bool> wall-dragging;
 in property<int> wall-highlight:-1;
 in property<int> wall-preview:-1;
 in property<int> wall-marker:-1;
 out property<WallPose> wall-pose:{x:root.wall-x,y:root.wall-y,unit:root.wall-unit,seam:root.wall-seam,dragging:root.wall-dragging};
 in property<int> wall-current:-1;
 callback wall-input(WallGesture,float,float,float) -> int;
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
 property<length> folder-height:(max(1,sources.length) + (root.connect-link ? 1 : 0))*root.nav-step * root.folder-open;
 property<length> folder-space:43px + root.folder-height;
 property<length> list-space:max(1,lists.length - 6)*root.nav-step * root.list-open;
 in property<bool> nav-custom;
 in property<[NavigationRow]> nav-rows;
 in property<bool> nav-home:true;
 in property<string> home-label:"主页";
 in property<string> home-icon:"home";
 property<length> library-space:root.nav-custom ? root.nav-rows.length*root.nav-step + 10px : 42px + 8*root.nav-step;
 property<length> extensions-space:root.widgets-side.length>0 ? 41px + root.widgets-side.length*root.nav-step : 0px;
 in property<int> online-rank:0;
 property<length> online-extent:root.online-rank<0 ? 0px : root.online-height;
 in property<int> library-rank:1;
 property<length> library-extent:root.library-rank<0 ? 0px : root.library-space;
 in property<int> folders-rank:2;
 property<length> folders-extent:root.folders-rank<0 ? 0px : root.folder-space;
 in property<int> lists-rank:3;
 property<length> lists-extent:root.lists-rank<0 ? 0px : 43px + root.list-space;
 in property<int> extensions-rank:4;
 property<length> extensions-extent:root.extensions-rank<0 ? 0px : root.extensions-space;
 pure function section-offset(rank:int)->length {return (root.online-rank<rank ? root.online-extent : 0px) + (root.library-rank<rank ? root.library-extent : 0px) + (root.folders-rank<rank ? root.folders-extent : 0px) + (root.lists-rank<rank ? root.lists-extent : 0px) + (root.extensions-rank<rank ? root.extensions-extent : 0px);}
 property<length> folder-top:root.section-offset(root.folders-rank) + 34px;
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
   if root.wall-active {return -1;}
   if x<root.side {
     if root.folders-rank<0 || root.preferences || root.folders-collapsed || y<side-scroll.y || y>=side-scroll.y+side-scroll.height {return -1;}
     let offset=y - side-scroll.y - side-scroll.content-y - root.folder-top;
     if offset>=root.folder-height {return -1;}
     let row=floor((offset + (1 - root.folder-open)*9px)/root.nav-step);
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
 in property<string> widget-owner;
 in property<string> widget-summary;
 in property<[FieldValue]> widget-rows;
 in property<[Widget]> widget-choices;
 in property<[string]> widget-actions;
 callback widget(string,string);
 callback choose-widget(int);
 pure callback filter-addons([Addon],string,int)->[Addon];
 in property<[Addon]> addons;
 in property<[OwnerChoice]> ui-choices;
 callback choose-owner(string,string);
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
 callback addon-details(string)->string;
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
 property<bool> preferences:browser==3 || (browser>=5 && browser<=8) || (browser>=14 && browser<=16) || browser==18;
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
 in-out property<int> hover-zone;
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
 in-out property<bool> lyric-tools;
 in property<bool> lyric-tool-ready;
 in property<bool> song-paused;
 in property<bool> song-cached;
 in property<bool> can-supplement;
 in property<bool> can-fetch-lyrics;
 in property<bool> can-pause-lyrics;
 in-out property<bool> confirm-clear;
 changed song-menu=>{if !root.song-menu {root.lyric-tools=false;root.confirm-clear=false;}}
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
 // Keep the last resolved layout while the next sheet loads.
 in property<bool> lyrics-column;
 property<float> artwork-column:root.panel || (root.show-words && root.lyrics-column) ? 0.25 : 0.5;
 property<length> center-x:root.visual-width*root.artwork-column;
 property<length> artwork-y:root.visual-height*0.38;
 property<length> meta-y:root.visual-height*0.634;
 property<length> text-w:min(self.width*0.4375,self.height*0.84);
 out property<float> column-width:text-w/1px;
 out property<float> song-size:clamp(29px,min(self.width*0.038,self.height*0.054),76px)/1px;
 property<length> menu-width:274px;
 property<length> menu-height:(root.can-read ? 465px : 198px) + (root.widgets-player ? 46px : 0px) + (root.player-commands ? 43px : 0px);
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
 property<length> home-height:root.home-card-height + 54px;
 // Each pitch is a continuous function of the viewport. Reserve room for
 // the next card *before* it arrives. At a column threshold both formulas
 // return the same pitch, even if an animation was interrupted or reversed.
 pure function shelf-pitch(n:int, tile:length, edge:length, min-gap:length, max-gap:length) -> length {
    return clamp(min((root.available - tile)/max(1,n - 1),
                     (edge - tile + abs(root.available - edge))/n),
                 tile + min-gap, tile + max-gap);
 }
 // The sixth card is the last. Distribute the remaining pixels across
 // five gutters instead of leaving space for a seventh column on large screens.
 property<length> home-stride:root.home-fit==6 ? (root.available - root.home-tile)/5 :
    root.shelf-pitch(root.home-fit,root.home-tile,(root.home-fit + 1)*root.home-step - 18px,13px,28px);
 property<length> recent-height:root.albums.length==0 ? 0px : (1 + clamp(root.albums.length - root.grid-span,0,1))*(root.w + 67px);
 property<length> home-end:82px + root.home-scroll + max(root.feature-size>0px ? root.featured-y + root.home-height + 50px : 0px,root.recent-size>0px ? root.recent-y + root.recent-height - 19px : 0px);
 // Cache just the bounded cover rows, never the scrolling viewport or
 // the glass itself. Screen-size limits also bound the high-DPI backing.
 property<bool> cache-covers:!root.wall-active && root.underlay && !root.flat-bar && root.width<=3840phx && root.home-height + root.recent-height<=1400phx;
 property<length> grid-end:125px + root.before-content + gridview.content-y + ceil(root.albums.length/root.columns)*(root.w + 73px) - 73px;
 // At the last row, the amount of visible artwork can change by a single
 // pixel or a whole wheel step. Never flip the entire lens at its midline.
 property<length> art-end:root.browser==12 ? root.home-end : root.grid && root.chunks<=1 ? root.grid-end : 0px;
 // One contrast decision per lens. A partial cover under the bar needs
 // the same readable foreground as a full row, including during scrolling.
 property<float> art-coverage:Skin.dark || root.wall-active ? 1 : root.albums.length>0 ? clamp((root.art-end - root.dock-y + 12px)/24px,0,1) : 0;
 animate art-coverage{duration:root.still || (!root.grid && root.browser!=12) ? 0ms : 100ms;easing:ease-out;}
 property<bool> over-art:root.art-coverage>=0.72;
 // If even the last caption clears the lens, the background is known.
 // Avoid a GPU backdrop blend per glyph on tall windows.
 property<bool> on-paper:(root.browser==12 || (root.grid && root.chunks<=1)) && root.albums.length>0 && root.art-end + 78px<root.dock-y && root.art-coverage<0.001;
 property<length> content-left:root.wall-active ? 0px : root.side;
 out property<length> dock-w:min(720px,root.width - root.content-left - 62px);
 property<length> dock-h:58px;
 out property<length> dock-x:clamp((root.visual-width + root.content-left - root.dock-w)/2,root.content-left,root.width - root.dock-w);
 out property<length> dock-y:root.height - root.dock-h - 18px;
 callback refract();
 changed width=>{root.refract();}
 changed height=>{root.refract();}
 changed panel=>{if root.panel{root.song-menu=false;}else{root.queue-window();}}
 property<float> modal:root.drawer || root.create || root.source-dialog!=0 ? 1 : 0;
 animate modal{duration:root.still ? 0ms : 180ms;easing:ease-out;}
 changed page=>{root.recording=-1;root.hover-zone=0;root.controls=true;root.panel=false;root.song-menu=false;root.volume-menu=root.page==2;}
 in property<[CachedLyric]> cache-names;
 in property<[CachedLyric]> paused-names;
 in-out property<bool> paused-filter;
 in-out property<bool> confirm-resume;
 out property<[CachedLyric]> cache-rows:root.paused-filter ? root.paused-names : root.cache-names;
 changed paused-filter=>{root.deleting-cache="";root.cache-picker=-1;root.confirm-resume=false;}
 in property<[CacheOption]> cache-sources;
 in-out property<string> cache-choice;
 in-out property<int> cache-picker:-1;
 in property<bool> widgets-selection;
 in property<bool> widgets-album;
 in property<bool> widgets-playlist;
 in property<bool> widgets-cache;
 in-out property<string> deleting-cache;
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
    if root.context-command(k) { return; }
    if k=="folders"{root.show-sources();}
    else if k=="widget"{root.widget("track","");}
    else if k=="selection" || k=="album-tools" || k=="playlist-tools"{root.widget(k=="selection" ? "selection" : k=="album-tools" ? "album" : "playlist","");}
    else if k=="smart" || k=="save" || k=="delete" || k=="rename" || k=="batch"{root.named("editor",k);}
    else if k=="pick" || k=="copy-song" || k=="scan" || k=="mark-all" || k=="add"{root.action(k,0);}
    else {root.named(k,k=="remove" ? root.group : "");}
 }
 function submit-list(){
   root.action("submit-list",0);
   if !root.create {keys.focus();}
 }

 in property<color> skin-canvas:#fff;
 in property<color> skin-side:#f7f7fa;
 in property<int> skin-width:0;
 in property<int> skin-tile:208;
 in property<int> skin-radius:9;
 in property<string> skin-heading:"为你精选";
 in property<[Widget]> home-tools;
 in property<bool> widget-page;
 in property<[UiBlock]> widget-blocks;
 in property<int> widget-lines;
 in property<[UiBlock]> inline-blocks;
 in property<int> inline-lines;
 in property<string> inline-heading;
 in property<int> featured-rank:0;
 in property<int> recent-rank:1;
 in property<int> custom-rank:-1;
 in property<int> content-rank:0;
 callback inline-event(string,string);
 property<length> custom-height:(root.browser==12 ? root.inline-lines : min(2,root.inline-lines))*80px;
 property<length> feature-size:root.featured-rank<0 || root.albums.length==0 ? 0px : root.home-height + 77px;
 property<length> recent-size:root.recent-rank<0 || root.albums.length==0 ? 0px : root.recent-height + 77px;
 property<length> featured-y:(root.recent-rank<root.featured-rank ? root.recent-size : 0px) + (root.custom-rank<root.featured-rank ? root.custom-height : 0px);
 property<length> recent-y:(root.featured-rank<root.recent-rank ? root.feature-size : 0px) + (root.custom-rank<root.recent-rank ? root.custom-height : 0px);
 property<length> custom-y:(root.featured-rank<root.custom-rank ? root.feature-size : 0px) + (root.recent-rank<root.custom-rank ? root.recent-size : 0px);
 property<length> before-content:root.custom-rank<root.content-rank ? root.custom-height : 0px;
 in property<[UiBlock]> dock-layout;
 in property<[UiBlock]> cover-layout;
 in property<[UiBlock]> lyrics-layout;
 in property<int> cover-lines;
 in property<int> lyric-lines;
 in property<string> live-album;
 in property<string> live-artist;
 in property<string> plugin-font;
 callback plugin-action(string,string);
 callback release-panel();
 changed widget-key=>{if root.widget-key==""{root.release-panel();}}
 property<LiveTrack> current-track:{title:root.actual,artist:root.live-artist,album:root.live-album,playing:root.playing,elapsed:root.elapsed,remaining:root.rest,lyric:root.mini-line,translation:root.mini-secondary,art:root.large-art.width>0 && root.page==2 ? root.large-art : root.cover};

 property<length> side:page==4 ? 0px : root.skin-width>0 ? min(root.skin-width*1px,max(197px,self.width - 640px)) : clamp(round(self.width*0.19/1px)*1px,197px,238px);
 property<int> grid-count:0;
 property<int> grid-fit:max(3,floor((root.available + 10px)/(root.target-tile + 10px)));
 out property<int> columns:root.grid-count==0 ? root.grid-fit : root.grid-count;
 // Only the second row's origin moves. Nothing is reparented mid-flight.
 property<float> grid-span:root.columns;
 animate grid-span{duration:root.flow-shelf && root.browser==12 ? 360ms : 0ms;easing:cubic-bezier(0.36,0,0.25,1);}
 out property<length> target-tile:160px;
 // The animated span only shifts the origin of the incoming row.
 property<length> stride:root.shelf-pitch(root.grid-fit,root.w,(root.grid-fit + 1)*(root.w + 10px) - 18px,7px,27px);
 property<length> w:root.target-tile;
 property<int> grid-anchor:0;
 property<length> grid-residual:0px;
 changed available=>{
    // Keep an existing last card inside the right margin on a small reversal.
    if root.home-count==0 || root.home-fit>root.home-count || root.available + 18px<root.home-count*root.home-step {
        root.home-count=root.home-fit;
    }
    if root.grid-count==0 || root.grid-fit>root.grid-count || root.available + 18px<root.grid-count*(root.target-tile + 10px) {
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
 in property<[string]> key-names;
 callback refresh-keys();
 in property<bool> player-commands;
 in property<bool> mini-commands;
 in property<bool> queue-commands;
 in property<bool> line-commands;
 in property<string> double-command;
 in property<[TrackColumn]> track-columns;
 callback activate-song(int,int);
 callback context-command(string)->bool;
 callback extension-command(string)->bool;
 callback command-menu(string);
 in property<[string]> key-labels;
 in property<string> key-note;
 in property<bool> global-keys;
 in property<bool> media-keys;
 in-out property<int> recording:-1;
 callback configure-key(int);
 callback system-key(int);
 callback shortcut(string,bool,bool,bool,bool)->bool;
 keys:=FocusScope {key-pressed(e)=>{
 if root.recording>=0 {
    if e.text==Key.Escape {root.recording=-1;}
    else if e.text==Key.Backspace || e.text==Key.Delete {root.configure-key(-4);}
    else {root.shortcut(e.text,e.modifiers.control,e.modifiers.alt,e.modifiers.shift,e.repeat);}
    return accept;
 }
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
 if root.cache-picker>=0 && e.text==Key.Escape {root.cache-picker=-1;return accept;}
 if root.widget-key!=""{if e.text==Key.Escape{root.widget-key="";}return accept;}
 if root.shortcut(e.text,e.modifiers.control,e.modifiers.alt,e.modifiers.shift,e.repeat){return accept;}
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
 if e.text==Key.DownArrow{root.action("step",1);return accept;}
 if e.text==Key.UpArrow{root.action("step",-1);return accept;}
 if e.text==Key.Return{root.action("enter",0);return accept;}
 if e.text==Key.Escape{if root.inspector!=""{root.inspector="";}else if root.panel{root.panel=false;}else if root.create{root.create=false;}else if root.drawer{root.drawer=false;}else if root.wall-active{root.action("home-view",0);}else{root.action("back",0);}return accept;}
 return reject;}}
 if root.wall-active && root.underlay:CoverWall {
    x:0; y:0; width:100%; height:100%;
    cells:root.wall-cells;
    offset-x:root.wall-x;offset-y:root.wall-y;unit:root.wall-unit;seam:root.wall-seam;
    dragging:root.wall-dragging;highlight:root.wall-highlight;preview:root.wall-preview;
    blocked:root.drawer || root.create || root.panel || root.inspector!="" || root.page!=12;
    dock-x:root.dock-x; dock-y:root.dock-y; dock-w:root.dock-w; header:root.chrome ? 60px : 0px;
    marker:root.wall-marker; flat:root.flat-bar || Skin.material=="solid";
    still:root.still; current:root.playing ? root.wall-current : -1;
    input(k,x,y,d)=>{return root.wall-input(k,x,y,d);}
    play(i,id)=>{keys.focus();root.action(id==root.wall-current ? "toggle" : "play",i);}
    menu(x,y,i)=>{root.open-actions(x + 254px,y,i);}
 }
 // Only the first 60 px belong to the title bar. The fade below it
 // stays transparent to pointer input, including the first row of covers.
 if root.wall-active && root.underlay:Rectangle {
    x:0;y:0;width:100%;height:118px;
    background:@linear-gradient(180deg,#08080cb8 0%,#08080c78 32%,#08080c2c 65%,#08080c00 100%);
    if root.chrome:TitleStrip {
       x:6px;y:6px;width:parent.width - 12px;height:54px;immediate:root.direct-drag;
       grab=>{root.drag-window();} zoom=>{root.zoom-window();}
    }
 }
 if root.preferences && root.underlay:Rectangle{background:Skin.dark ? root.skin-canvas : #f7f7f9;}
 Rectangle{visible:root.underlay && !root.wall-active;x:0;y:0;width:root.side;height:100%;
 // The visible inset and the window hit targets are independent.
 Rectangle{x:8px;y:8px;width:parent.width - 10px;height:parent.height - 16px;border-radius:18px;
  background:root.skin-side;drop-shadow-color:Skin.dark-side ? #00000038 : #18203821;drop-shadow-blur:17px;drop-shadow-offset-y:2px;
  Rectangle{clip:true;border-radius:parent.border-radius;
   if Skin.ambient-light && Skin.material!="solid":Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;opacity:Skin.dark-side ? 0.045 : 0.029;}
   Rectangle{border-radius:parent.border-radius;border-width:1px;border-color:Skin.dark-side ? #ffffff10 : #ffffff90;}
  }
 }
 if !root.chrome:Image{x:23px;y:20px;width:25px;height:self.width;source:@image-url("icons/app.svg");}
 if !root.chrome:SideText{x:56px;y:15px;height:36px;text:"Side B";font-weight:700;font-size:19px;letter-spacing:-0.5px;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;height:55px;width:parent.width - 6px;zoom=>{root.zoom-window();}}
 Rectangle{visible:!root.preferences;x:0;y:0;width:100%;height:100%;
 Field{x:16px;y:root.chrome ? 53px : 61px;width:parent.width - 26px;search:true;hint:"搜索";dismiss=>{keys.focus();if root.query!=""{root.query="";root.named("search","");}else{root.action("back",0);}}focused=>{if root.query==""{root.action("nav",8);}}text <=> root.query;edited(s)=>{root.named("search",s);}accepted=>{root.action("enter",0);keys.focus();}}
 if root.nav-home:Nav{x:16px;y:root.chrome ? 88px : 96px;width:parent.width - 26px;title:root.home-label;active:root.browser==12;icon:root.home-icon;fire=>{keys.focus();root.action("nav",7);}}
 side-scroll:=EdgeScroll{edge:8px;x:8px;y:(root.chrome ? 101px : 109px) + (root.nav-home ? root.nav-step : 0px);width:parent.width - 16px;height:parent.height - self.y - 61px;content-height:root.section-offset(6) + 7px;
 for link[i] in root.source-links:Rectangle{
   visible:root.online-rank>=0;x:8px;y:root.section-offset(root.online-rank) + i*root.nav-step;height:root.nav-step;width:root.side - 26px;
   if self.y + side-scroll.content-y > -74px && self.y + side-scroll.content-y < side-scroll.height + root.nav-step:Rectangle{
    if link.section:SideText{x:11px;width:parent.width - 48px;text:link.title;font-size:12px;font-weight:650;color:Skin.side-hint;}
    if link.section && link.create:Btn{x:parent.width - 37px;icon:"plus";plain:true;accessible-label:"新建歌单";fire=>{root.source-command("sidebar",i,"");}}
    if !link.section:Nav{x:0;width:100%;title:link.title;icon:link.icon;
     active:root.browser==19 && link.mount==root.source-mount && link.key==root.source-key;
     fire=>{keys.focus();root.source-command("sidebar",i,"");}}
   }
 }
 if root.library-rank>=0 && root.nav-custom:Rectangle{
 x:0;y:root.section-offset(root.library-rank);width:100%;height:root.library-space;
 for row[j] in root.nav-rows:Rectangle{
   x:8px;y:j*root.nav-step;width:root.side - 26px;height:root.nav-step;
   if row.route==-1:SideText{x:11px;width:parent.width - 16px;text:row.title;font-size:12px;font-weight:650;color:Skin.side-hint;}
   if row.route!=-1:Nav{width:100%;title:row.title;icon:row.icon;
    active:row.route==0 ? root.browser==0 : row.route==1 ? root.browser==10 : row.route==2 ? root.browser==9 : row.route==9 ? root.browser==17 : row.route>=3 && row.route<=6 && root.browser==1 && root.collection<0 && root.query=="" && root.group==["","","","全部歌曲","我喜欢的","最近播放","常听歌曲"][row.route];
    fire=>{keys.focus();if row.widget!=""{root.widget("sidebar",row.widget);}else{root.action("nav",row.route);}}
   }
 }
 }
 if root.library-rank>=0 && !root.nav-custom:Rectangle{x:0;y:root.section-offset(root.library-rank);width:100%;height:root.library-space;
 SideText{x:18px;y:3px;height:25px;text:"资料库";font-size:12px;font-weight:700;color:Skin.side-hint;}
 for item[i] in ["最近添加","艺人","专辑","全部歌曲","喜欢的歌曲","最近播放","常听歌曲"]:Nav{
 x:8px;y:32px + i*root.nav-step;width:root.side - 26px;title:item;icon:["time","artist","album","music","heart","list","star"][i];
 active:i==0 ? root.browser==0 : i==1 ? root.browser==10 : i==2 ? root.browser==9 : root.browser==1 && root.collection<0 && root.query=="" && root.group==["","","","全部歌曲","我喜欢的","最近播放","常听歌曲"][i];
 fire=>{keys.focus();root.action("nav",i);}
 }
 Nav{x:8px;y:32px + 7*root.nav-step;width:root.side - 26px;title:"歌词缓存";active:root.browser==17;icon:"lyrics";fire=>{keys.focus();root.action("nav",9);}}
 }
 if root.folders-rank>=0:Rectangle{x:0;y:root.section-offset(root.folders-rank);width:100%;height:root.folder-space;
 Disclosure{x:18px;y:1px;width:root.side - 80px;title:"音乐来源";arrow-x:56px;expanded:!root.folders-collapsed;still:root.still;toggle=>{keys.focus();root.action("toggle-folders",0);}}
 Btn{x:root.side - 60px;y:1px;icon:"plus";plain:true;accessible-label:"添加音乐文件夹";fire=>{keys.focus();root.action("folder",0);}}
 Rectangle{x:0;y:34px;width:root.side - 16px;height:root.folder-height;clip:true;visible:root.folder-open>0;
  Rectangle{y:(root.folder-open - 1)*9px;opacity:root.folder-open;height:(max(1,root.sources.length) + (root.connect-link ? 1 : 0))*root.nav-step;
   if root.connect-link:Nav{x:8px;y:max(1,root.sources.length)*root.nav-step;width:root.side - 26px;title:"连接音乐来源";icon:"music";fire=>{root.source-command("open",0,"");}}
   if root.sources.length==0:Nav{x:8px;y:0px;width:root.side - 26px;title:"添加文件夹";icon:"folder";fire=>{keys.focus();root.action("folder",0);}}
   for folder[i] in root.sources:Rectangle{x:8px;y:i*root.nav-step;width:root.side - 26px;height:root.nav-step;
    Nav{width:100%;title:folder.label;badge:folder.count;icon:"folder";active:root.displaying-source && root.collection==i;
     highlight:root.track-target==i || root.drop-folder==i;
     fire=>{keys.focus();root.action("collection",i);}
    }
   }
  }
 }
 }
 if root.lists-rank>=0:Rectangle{x:0;y:root.section-offset(root.lists-rank);width:100%;height:root.lists-extent;
 Disclosure{x:18px;y:1px;width:root.side - 80px;title:"播放列表";arrow-x:53px;expanded:!root.playlists-collapsed;still:root.still;toggle=>{keys.focus();root.action("toggle-lists",0);}}
 Btn{x:root.side - 60px;y:1px;icon:"plus";plain:true;accessible-label:"新建播放列表";fire=>{keys.focus();root.named("editor","create");}}
 Rectangle{x:0;y:34px;width:root.side - 16px;height:root.list-space;clip:true;visible:root.list-open>0;
  Rectangle{y:(root.list-open - 1)*9px;opacity:root.list-open;height:max(1,root.lists.length - 6)*root.nav-step;
   if root.lists.length<=6:Btn{x:8px;y:0px;width:148px;text:"新建播放列表";icon:"plus";plain:true;fire=>{keys.focus();root.named("editor","create");}}
   for name[i] in root.lists:Rectangle{x:8px;y:(i - 6)*root.nav-step;width:root.side - 26px;height:root.nav-step;visible:i>=6;
   Nav{width:100%;title:name;icon:"list";active:root.browser==1 && root.group==name;fire=>{keys.focus();root.named("list",name);}}}
  }
 }
 }
 if root.extensions-rank>=0 && root.widgets-side.length>0:Rectangle{x:0;y:root.section-offset(root.extensions-rank);width:root.side - 24px;height:34px+root.widgets-side.length*root.nav-step;
  SideText{x:18px;y:0;height:25px;text:"扩展";font-size:12px;font-weight:700;color:Skin.side-hint;}
  for side-widget[i] in root.widgets-side:Rectangle{x:8px;y:30px + i*root.nav-step;width:root.side - 26px;height:root.nav-step;
   Nav{width:100%;title:side-widget.title;icon:"plugin";fire=>{keys.focus();if !root.extension-command(side-widget.key){root.widget("sidebar",side-widget.key);}}}
   if side-widget.badge!="":Rectangle{x:parent.width - 64px;width:60px;height:22px;border-radius:11px;background:Skin.dark-side ? #ffffff1f : #e6e6eb;
    SideText{font-size:11px;font-weight:600;text:side-widget.badge;color:Skin.side-hint;horizontal-alignment:center;}
   }
  }
 }
 }
 Nav{x:16px;y:parent.height - 51px;width:parent.width - 26px;title:"设置";icon:"settings";fire=>{keys.focus();root.action("page",16);}}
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
 if root.chrome && !root.wall-active:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x: -31px;y: -18px;height:57px;width:parent.width + 56px;zoom=>{root.zoom-window();}}
 if root.browser==19:Rectangle{
  property<bool> nested:root.source-nested;
  if self.nested:Btn{dark:Skin.dark;x:0;y:8px;icon:"back";muted:true;fire=>{root.source-command("back",0,"");}}
  LibraryText{x:parent.nested ? 39px : 0px;y:0;height:48px;width:max(0px,parent.width - 305px);text:root.inline-heading=="" ? root.source-title : root.inline-heading;font-size:Skin.title;font-weight:700;letter-spacing:-0.7px;}
  if root.source-actions.rename:Btn{dark:Skin.dark;x:parent.width - 261px;y:9px;icon:"edit";muted:true;accessible-label:"重命名歌单";fire=>{root.source-command("rename-current",0,"");}}
  if root.source-actions.delete:Btn{dark:Skin.dark;x:parent.width - 227px;y:9px;icon:"close";muted:true;accessible-label:"删除歌单";fire=>{root.source-command("delete-current",0,"");}}
  if root.source-actions.unsubscribe:Btn{dark:Skin.dark;x:parent.width - 193px;y:9px;icon:"minus";muted:true;accessible-label:"取消收藏";fire=>{root.source-command("unsubscribe-current",0,"");}}
  if root.source-items.length>0 && root.source-items[0].track:Btn{dark:Skin.dark;x:parent.width - 155px;y:9px;width:105px;icon:"play";text:root.source-prev ? "播放本页" : "从头播放";accent:true;fire=>{root.source-command("select",0,"");}}
  Btn{dark:Skin.dark;x:parent.width - 34px;y:9px;icon:"repeat";muted:true;accessible-label:"刷新";fire=>{root.source-command("refresh",0,"");}}
  if root.source-quality!="":Btn{dark:Skin.dark;x:parent.width - 308px;y:46px;width:130px;height:26px;plain:true;text:"音质 · "+root.source-quality;accessible-label:"切换音质，下次播放生效";fire=>{root.source-command("quality",0,"");}}
  LibraryText{x:1px;y:46px;height:24px;width:max(0px,parent.width - (root.source-quality=="" ? 203px : 320px));color:Skin.secondary;font-size:13px;text:root.source-note==" " ? root.source-mount=="" ? "" : "音乐来源" : root.source-note;}
  if root.source-prev:Btn{dark:Skin.dark;x:parent.width - 171px;y:46px;width:82px;height:26px;plain:true;text:"上一页";fire=>{root.source-command("prev",0,"");}}
  if root.source-more:Btn{dark:Skin.dark;x:parent.width - 82px;y:46px;width:82px;height:26px;plain:true;text:"下一页";fire=>{root.source-command("next",0,"");}}
  if root.source-question=="" && root.inline-lines>0:EdgeScroll{
    x:0;y:root.content-rank<0 || root.before-content>0px ? 82px : parent.height - root.custom-height;
    width:100%;height:root.custom-height;content-height:root.inline-lines*80px;
   PluginGrid{width:100%;height:root.inline-lines*80px;scroll-offset:parent.content-y;viewport-height:root.custom-height;track:root.current-track;volume:root.volume;position:root.position;panel:true;
   enter:!root.still;items:root.inline-blocks;lines:root.inline-lines;
   fire(k,v)=>{root.inline-event(k,v);}
   adjust(k,n)=>{root.action(k,n);}
  }}
  if root.source-question=="" && root.source-items.length>0 && root.content-rank>=0:SourceTable{
    y:82px + root.before-content;height:max(0px,parent.height - 82px - root.custom-height);items:root.source-items;offset:root.source-offset;
    playing:root.playing;active-path:root.source-playing;mount:root.source-mount;still:root.still;
    action(op,index)=>{root.source-command(op,index,"");}
  }
    if root.source-question!="":Rectangle{
     x:24px;y:98px;width:parent.width - 48px;height:185px;background:Skin.dark ? #303034 : white;border-radius:14px;
     LibraryText{x:20px;y:16px;width:parent.width - 40px;height:45px;wrap:word-wrap;text:root.source-question;font-weight:600;}
     Rectangle{x:20px;y:68px;width:parent.width - 40px;height:40px;background:Skin.dark ? #ffffff12 : #f2f2f5;border-radius:8px;visible:root.source-input;
      answer:=TextInput{x:10px;width:parent.width - 20px;height:40px;single-line:true;vertical-alignment:center;}}
     Btn{dark:Skin.dark;x:parent.width - 183px;y:127px;width:72px;text:"取消";fire=>{root.source-command("cancel",0,"");}}
     Btn{dark:Skin.dark;x:parent.width - 101px;y:127px;width:82px;text:"确认";red:true;fire=>{root.source-command("confirm",0,answer.text);}}
    }
 }
 if root.browser==17:Rectangle{
 LibraryText{x:0;y:0;height:46px;text:"歌词缓存";font-size:Skin.title;font-weight:700;}
 Btn{dark:Skin.dark;x:parent.width - 182px;y:9px;width:62px;plain:true;text:root.cache-loading ? "读取中" : "刷新";fire=>{root.action("refresh-lyric-cache",0);}}
 Btn{dark:Skin.dark;x:parent.width - 112px;y:9px;width:112px;icon:"folder";text:"打开文件夹";fire=>{root.action("open-lyric-cache",-1);}}
 LibraryText{x:1px;y:46px;height:21px;width:parent.width - 2px;color:Skin.secondary;font-size:13px;text:root.cache-path;}
 Rectangle{x:0;y:78px;width:209px;height:32px;border-radius:16px;background:Skin.dark ? #ffffff12 : #eeeeF2;
    Rectangle{x:root.paused-filter ? 104px : 2px;y:2px;width:103px;height:28px;border-radius:14px;background:Skin.dark ? #55555b : white;
        drop-shadow-blur:3px;drop-shadow-offset-y:1px;drop-shadow-color:#00000017;
        animate x{duration:root.still ? 0ms : 160ms;easing:ease-out;}}
    for tab[i] in ["歌词文件","已暂停  " + root.paused-names.length]:Rectangle{x:i*102px + 2px;width:103px;height:32px;
        LibraryText{width:100%;font-weight:(i==1)==root.paused-filter ? 600 : 400;font-size:13px;horizontal-alignment:center;text:tab;}
        TouchArea{mouse-cursor:pointer;clicked=>{root.paused-filter=i==1;cache-list.content-y=0px;}}
    }
 }
 if root.paused-filter && root.paused-names.length>0 && !root.cache-loading:Btn{dark:Skin.dark;x:parent.width - 116px;y:78px;width:116px;plain:true;text:root.confirm-resume ? "确认全部恢复" : "全部恢复";fire=>{if root.confirm-resume {root.action("resume-all-lyrics",0);} else {root.confirm-resume=true;}}}
 if root.paused-filter && root.confirm-resume:Btn{dark:Skin.dark;x:parent.width - 181px;y:78px;width:63px;plain:true;text:"取消";fire=>{root.confirm-resume=false;}}
 if root.cache-rows.length==0:LibraryText{width:100%;horizontal-alignment:center;color:Skin.dark ? Skin.secondary : #808086;text:root.cache-loading ? "正在读取…" : root.paused-filter && root.cache-note=="暂无缓存歌词" ? "没有暂停自动匹配的歌曲" : root.cache-note;}
 cache-list:=EdgeScroll{edge:31px;y:123px;x:0;width:100%;height:parent.height - 123px;content-height:root.cache-rows.length*44px;
 for entry[i] in root.cache-rows:Rectangle{x:0;y:i*44px;height:44px;width:root.width - root.side - 62px;
 if self.y + cache-list.content-y > -132px && self.y + cache-list.content-y < cache-list.height + 88px:Rectangle{
 background:mod(i,2)==0 ? (Skin.dark ? #ffffff0c : #f6f6f8) : transparent;border-radius:7px;
 Icon{x:12px;width:17px;height:17px;ink:#737378;name:"lyrics";}
 property<bool> confirming:root.deleting-cache==entry.name;
 LibraryText{x:40px;y:entry.origin=="" ? 0px : 2px;height:entry.origin=="" ? 44px : 22px;width:parent.width - 282px;font-size:13px;text:entry.title;}
 if entry.origin!="":LibraryText{x:40px;y:23px;height:17px;width:parent.width - 282px;color:Skin.secondary;font-size:11px;text:entry.origin;}
 if !root.cache-loading && entry.managed && entry.index>=0 && root.cache-sources.length>0 && root.deleting-cache!=entry.name:Btn{dark:Skin.dark;x:parent.width - 238px;width:74px;plain:true;text:"选来源…";fire=>{root.cache-picker=i;}}
 if !root.cache-loading && (entry.retry || root.deleting-cache==entry.name):Btn{dark:Skin.dark;x:parent.width - 164px;width:80px;plain:true;text:parent.confirming ? "取消" : "重新获取";fire=>{if parent.confirming {root.deleting-cache="";} else {root.action("retry-lyric-cache",i);}}}
 if !root.cache-loading && entry.managed:Btn{dark:Skin.dark;x:parent.width - 84px;width:84px;plain:true;text:parent.confirming ? "确认清除" : "清除缓存";fire=>{if parent.confirming {root.action("clear-lyric-cache",i);} else {root.deleting-cache=entry.name;}}}
 if !root.cache-loading && root.paused-filter && entry.legacy:Btn{dark:Skin.dark;x:parent.width - 202px;width:86px;plain:true;text:"保持暂停";fire=>{root.action("keep-lyric-pause",i);}}
 if !root.cache-loading && root.paused-filter:Btn{dark:Skin.dark;x:parent.width - 116px;width:116px;plain:true;text:"恢复自动匹配";fire=>{root.action("resume-lyric-cache",i);}}
 }
 }
 }
 }
 if root.browser==17 && root.widgets-cache:Btn{dark:Skin.dark;x:parent.width - 262px;y:9px;width:74px;text:"扩展";fire=>{root.widget("cache","");}}
 if root.browser==17 && root.cache-picker>=0 && root.cache-picker<root.cache-names.length:Rectangle{
   background:#10101832;TouchArea{clicked=>{root.cache-picker=-1;}}
   Rectangle{width:min(parent.width - 40px,380px);height:min(parent.height - 44px,74px + root.cache-sources.length*42px);background:Skin.dark ? #303034 : white;border-radius:18px;
     TouchArea{}
     LibraryText{x:20px;y:13px;width:parent.width - 75px;height:30px;font-weight:700;text:"选择歌词来源";}
     Btn{dark:Skin.dark;x:parent.width - 48px;y:10px;width:36px;plain:true;icon:"close";fire=>{root.cache-picker=-1;}}
     EdgeScroll{x:12px;y:54px;width:parent.width - 24px;height:parent.height - 64px;content-height:root.cache-sources.length*42px;
       for option[j] in root.cache-sources:Btn{dark:Skin.dark;x:0;y:j*42px;width:parent.width;height:38px;text:option.label;fire=>{root.cache-choice=option.key;root.action("choose-lyric-cache",root.cache-picker);root.cache-picker=-1;}}
     }
   }
 }
 if root.browser==13:Rectangle{
 LibraryText{x:0;y:0;height:46px;text:"搜索";font-size:30px;font-weight:800;}
 LibraryText{x:0;y:55px;height:24px;text:"浏览分类";font-size:19px;font-weight:700;}
 if root.can-read:Btn{dark:Skin.dark;x:parent.width - 105px;y:51px;plain:true;width:105px;icon:"lyrics";text:"有歌词";fire=>{keys.focus();root.query="has:lyrics";root.named("search",root.query);}}
 for c[i] in ["喜欢的歌曲","常听歌曲","最近播放","艺人","专辑","最近添加","长篇曲目","从未播放","全部歌曲"]:Rectangle{
 x:mod(i,3)*(self.width + 16px);y:96px + floor(i/3)*(self.height + 16px);
 width:(parent.width - 32px)/3;height:min((parent.height - 145px)/3,self.width*0.55);
 background:[#dc244f,#6250b7,#cd541b,#176fa6,#a83677,#188474,#34406d,#7c5b45,#384b54][i];border-radius:13px;clip:true;
 Art{x:parent.width*0.56;y:parent.height*0.21;width:parent.width*0.49;height:self.width;pic:root.albums[i].art;}
 Rectangle{background:@linear-gradient(90deg,#00000038,#0000);}
 LibraryText{x:15px;y:12px;width:parent.width - 20px;height:30px;text:c;color:white;font-size:19px;font-weight:800;}
 Rectangle{background:cat.has-hover ? #fff2 : transparent;animate background{duration:150ms;}}
 cat:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();if i==6 || i==7{root.query=i==6 ? "sec>=300" : "!plays>=1";root.named("search",root.query);}else{root.action("nav",[4,6,5,1,2,0,0,0,3][i]);}}}
 }
 }
 if root.wall-active:GlassControl{
   x:parent.width - self.width + 13px; y: -7px;
   width:root.home-tools.length>0 ? 76px : 38px;height:38px;
   flat:root.flat-bar || Skin.material=="solid";
   Rectangle{background:#12121979;border-radius:19px;}
   if root.home-tools.length>0:Btn{x:1px;width:36px;bare:true;white:true;icon:"plugin";accessible-label:"主页扩展";fire=>{root.widget("home","");}}
   Btn{x:parent.width - 37px;width:36px;bare:true;white:true;icon:"album";accessible-label:"显示精选和最近添加";fire=>{root.action("home-view",0);}}
 }
 if root.browser==12 && !root.wall-active:Rectangle{
 Rectangle{
 LibraryText{x:0;y:0;height:50px;text:root.inline-heading=="" ? "主页" : root.inline-heading;font-size:30px;font-weight:700;}
 if root.home-has-music:Btn{dark:Skin.dark;x:parent.width - 32px;y:8px;plain:true;icon:"grid";accessible-label:"显示封面墙";fire=>{root.action("home-view",0);}}
 if root.home-tools.length>0:Btn{dark:Skin.dark;x:parent.width - (root.home-has-music ? 193px : 155px);y:8px;width:150px;icon:"plugin";text:root.home-tools.length>1 ? "扩展" : root.home-tools[0].title;fire=>{root.widget("home","");}}
 if root.albums.length==0 && root.inline-lines==0:Rectangle{
  y:54px;height:parent.height - 145px;
  Rectangle{width:88px;height:88px;y:parent.height*0.37 - 58px;border-radius:22px;background:@linear-gradient(145deg,#ff6981,#ec214a 60%,#d81842);drop-shadow-color:#ec244832;drop-shadow-blur:23px;drop-shadow-offset-y:7px;
   Icon{name:"music";width:46px;height:46px;ink:white;}
  }
  LibraryText{height:38px;y:parent.height*0.37 + 47px;text:"把喜欢的音乐放在一起";font-size:24px;font-weight:750;horizontal-alignment:center;}
  LibraryText{height:28px;y:parent.height*0.37 + 88px;text:"选择本地文件夹，自动整理歌曲、专辑和艺人。";color:Skin.dark ? Skin.secondary : #73737b;horizontal-alignment:center;}
  Rectangle{width:300px;height:40px;y:parent.height*0.37 + 136px;
   Btn{dark:Skin.dark;x:0;width:165px;height:36px;border-radius:18px;text:"添加音乐文件夹";icon:"plus";red:true;fire=>{root.action("folder",0);}}
   Btn{dark:Skin.dark;x:174px;width:126px;height:36px;border-radius:18px;text:"管理插件";icon:"plugin";fire=>{root.action("page",15);}}
  }
 }
 if root.albums.length>0 || root.inline-lines>0:EdgeScroll{
 edge:31px;content-y <=> root.home-scroll;
 x:0;y:58px;width:100%;height:parent.height - 58px;

 content-height:root.feature-size + root.recent-size + root.custom-height + 71px;
 if root.inline-lines>0:PluginGrid{x:0;y:root.custom-y;width:100%;height:root.custom-height;scroll-offset:root.home-scroll + root.custom-y;viewport-height:parent.height;track:root.current-track;volume:root.volume;position:root.position;panel:true;
   enter:!root.still;items:root.inline-blocks;lines:root.inline-lines;
   fire(k,v)=>{root.inline-event(k,v);}
   adjust(k,n)=>{root.action(k,n);}}
 if root.feature-size>0px:LibraryText{x:0;y:root.featured-y;height:42px;text:root.skin-heading;font-size:20px;font-weight:700;}
 for idx[i] in root.picks:Rectangle{
 property<Tile> a:root.albums[idx];
 property<bool> in-layout:root.feature-size>0px && i<root.home-cols;
 opacity:self.in-layout ? 1 : 0;
 animate opacity{duration:root.flow-shelf ? 200ms : 0ms;easing:ease-out;}
 visible:self.opacity>0.001;

 cache-rendering-hint:root.cache-covers;
 x:round(i*root.home-stride/1px)*1px;y:root.featured-y + 45px;width:root.home-tile;height:root.home-height;
 border-radius:root.skin-radius*1px;clip:true;background:a.tint;
 property<float> grow:featurehit.has-hover || play.has-hover || featurehitsave.has-hover ? 1.035 : 1;
 animate grow {duration:root.still ? 0ms : 270ms;easing:ease-out;}
 Rectangle{x:0;y:0;width:100%;height:self.width;clip:true;
  Art{width:100%;height:100%;border-radius:0px;transform-scale-x:grow*100%;transform-scale-y:grow*100%;pic:a.art;}
 }
 LibraryText{x:9px;y:parent.width + 6px;width:parent.width - 18px;height:21px;font-size:14px;font-weight:600;color:white;text:a.name;horizontal-alignment:center;}
 LibraryText{x:9px;y:parent.width + 27px;width:parent.width - 18px;height:19px;font-size:12px;color:#ffffffde;text:a.sub;horizontal-alignment:center;}
 featurehit:=TouchArea{enabled:parent.in-layout;mouse-cursor:pointer;clicked=>{root.action("album",idx);}}
 featurehitsave:=TouchArea{x:10px;y:10px;width:32px;height:32px;mouse-cursor:pointer;accessible-role:button;accessible-label:"添加到播放列表";clicked=>{root.action("save-tile",idx);}
 Rectangle{background:#fffffff2;border-radius:16px;opacity:featurehit.has-hover || parent.has-hover ? 1 : 0;Icon{name:"plus";ink:#e92749;}}}
 play:=TouchArea{enabled:parent.in-layout;x:parent.width - 50px;y:12px;width:38px;height:38px;mouse-cursor:pointer;clicked=>{root.action("tile-play",idx);}
 Rectangle{opacity:featurehit.has-hover || play.has-hover ? 1 : 0;animate opacity{duration:160ms;}border-radius:19px;background:#ffffffda;Icon{name:"play";}}}
 }
 if root.recent-size>0px:Rectangle{x:0;y:root.recent-y;height:40px;width:111px;
  LibraryText{x:0;width:86px;height:100%;text:"最近添加";font-size:20px;font-weight:700;}
  Icon{x:83px;width:17px;height:17px;name:"back";transform-rotation:180deg;ink:all-recent.has-hover ? Skin.accent : Skin.secondary;}
  all-recent:=TouchArea{mouse-cursor:pointer;accessible-role:button;accessible-label:"查看最近添加";clicked=>{root.action("nav",0);}}
 }
 Rectangle{visible:root.recent-size>0px;x:0;y:root.recent-y + 48px;width:100%;height:root.recent-height;clip:true;cache-rendering-hint:root.cache-covers;
 // The shelf owns at most two visible rows, even when the library is huge.
 for i in min(root.albums.length,ceil(root.grid-span)*2):Rectangle{
 property<Tile> a:root.albums[i];
 // Separate row instances let a cover exit and enter concurrently.
 x:0;y:0;width:100%;height:100%;
 for row in [0,1]:Rectangle{
 opacity:row==0 ? clamp(root.grid-span - i,0,1) : clamp(i + 1 - root.grid-span,0,1)*clamp(root.grid-span*2 - i,0,1);
 visible:self.opacity>0.001;
 x:(i - row*root.grid-span)*root.stride;
 y:row*(root.w + 67px);width:root.w;height:root.w + 54px;
 Art{x:0;y:0;width:root.w;height:root.w;pic:a.art;}
 LibraryText{x:0;y:root.w + 6px;height:20px;width:100%;text:a.name;font-size:13px;font-weight:550;}
 LibraryText{x:0;y:root.w + 26px;height:20px;width:100%;text:a.sub;font-size:13px;color:Skin.dark ? Skin.secondary : #77777d;}
 recenthit:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("album",i);}}
 recenthitsave:=TouchArea{x:10px;y:10px;width:32px;height:32px;mouse-cursor:pointer;accessible-role:button;accessible-label:"添加到播放列表";clicked=>{root.action("save-tile",i);}
 Rectangle{background:#fffffff2;border-radius:16px;opacity:recenthit.has-hover || parent.has-hover ? 1 : 0;Icon{name:"plus";ink:#e92749;}}}
 }
 }
 }
 }
 }
 }

 if (root.grid || root.table) && root.inline-lines>0:EdgeScroll{
   x:0;y:root.content-rank<0 || root.before-content>0px ? 0px : parent.height - root.custom-height - 98px;
   width:100%;height:root.custom-height;content-height:root.inline-lines*80px;
   PluginGrid{width:100%;height:root.inline-lines*80px;scroll-offset:parent.content-y;viewport-height:root.custom-height;track:root.current-track;volume:root.volume;position:root.position;panel:true;
   enter:!root.still;items:root.inline-blocks;lines:root.inline-lines;
   fire(k,v)=>{root.inline-event(k,v);}
   adjust(k,n)=>{root.action(k,n);}
 }}
  Rectangle{visible:(root.grid || root.table) && root.content-rank>=0;height:max(0px,parent.height - (root.chunks>1 ? 94px : 0px) - root.custom-height - (root.custom-height>0px && root.before-content==0px ? 98px : 0px));y:root.before-content;
 property<length> offset:root.browser==11 ? 106px : 0px;
 if root.browser==11:Art{x:0;y:1px;width:163px;height:163px;pic:root.hero;}
 if root.browser==11:LibraryText{x:185px;y:58px;height:24px;width:parent.width - 200px;color:#ec264b;font-size:17px;text:root.detail-by;}
 if root.browser==11:Btn{dark:Skin.dark;x:parent.width - 94px;y:4px;icon:"back";text:"返回";plain:true;fire=>{root.action("back",0);}}
 property<bool> selecting:root.table && root.marks>0;
 property<length> toolbar:root.browser==11 ? 287px : self.selecting ? 340px : root.has-actions ? 358px : 250px;
 LibraryText{x:root.browser==11 ? 185px : 0px;y:root.browser==11 ? 11px : 0px;height:46px;width:parent.width - parent.toolbar - 16px;text:root.inline-heading=="" ? root.heading : root.inline-heading;font-size:Skin.title;font-weight:700;letter-spacing:-0.7px;}
 LibraryText{x:root.browser==11 ? 186px : 1px;y:root.browser==11 ? 87px : 46px;height:21px;width:parent.width - (root.browser==11 ? 202px : 12px);text:parent.selecting ? "已选择 " + root.marks + " 首歌曲" : root.subtitle;font-size:13px;color:Skin.dark ? Skin.secondary : #777780;}
 if !self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 185px : parent.width - parent.toolbar;y:root.browser==11 ? 129px : 13px;width:101px;text:"播放全部";icon:"play";sz:13px;plain:true;fire=>{root.action("all",0);}}
 if !self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 295px : parent.width - parent.toolbar + 109px;y:root.browser==11 ? 129px : 13px;width:101px;text:"随机播放";icon:"shuffle";sz:15px;plain:true;fire=>{root.action("random",0);}}
 if root.has-actions && !self.selecting:Btn{dark:Skin.dark;x:parent.width - 140px;y:13px;width:105px;text:root.displaying-source ? "添加歌曲" : "添加文件夹";icon:"plus";sz:14px;plain:true;fire=>{keys.focus();if root.displaying-source{root.action("pick-songs",root.collection);}else{root.action("folder",0);}}}
 if !self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 403px : parent.width - 32px;y:root.browser==11 ? 129px : 13px;icon:"more";muted:true;fire=>{root.open-actions(self.absolute-position.x+self.width,self.absolute-position.y+37px,-1);}}
 if self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 185px : parent.width - 332px;y:root.browser==11 ? 129px : 13px;width:90px;text:"取消选择";fire=>{root.action("unmark",0);}}
 if self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 286px : parent.width - 232px;y:root.browser==11 ? 129px : 13px;width:106px;text:"加入列表…";fire=>{keys.focus();root.named("editor","marked");}}
 if self.selecting:Btn{dark:Skin.dark;x:root.browser==11 ? 402px : parent.width - 116px;y:root.browser==11 ? 129px : 13px;width:116px;text:"复制到…";icon:"folder";accent:true;fire=>{root.action("copy-selection",0);}}
 Rectangle{x:0;y:80px + parent.offset;width:100%;height:1px;background:Skin.separator;}
 if root.chunks>1:Rectangle{x:0;y:parent.height - 36px;height:34px;width:100%;
 Btn{dark:Skin.dark;x:parent.width/2 - 160px;text:"上一页";plain:true;fire=>{root.action("chunk",-1);}}
 LibraryText{x:parent.width/2 - 59px;width:118px;text:(root.chunk+1)+"  /  "+root.chunks;horizontal-alignment:center;}
 Btn{dark:Skin.dark;x:parent.width/2 + 68px;text:"下一页";plain:true;fire=>{root.action("chunk",1);}}}
 Rectangle{visible:root.grid;x:0;y:101px;width:parent.width;height:parent.height - (root.chunks>1 ? 142px : 101px);
 gridview:=EdgeScroll{edge:31px;
 scrolled=>{let index=round(-self.content-y/(root.w + 73px));root.grid-anchor=index*root.columns + floor(root.columns/2);root.grid-residual=-self.content-y - index*(root.w + 73px);}
 x:0;y:0;height:100%;width:100%;content-height:102px + ceil(root.albums.length/root.columns)*(root.w + 73px);
 for i in (root.grid ? root.albums.length : 0):Rectangle{
 property<Tile> a:root.albums[i];
 x:round(mod(i,root.columns)*root.stride/1px)*1px;y:floor(i/root.columns)*(root.w + 73px);
 width:root.w;height:self.width + 64px;
 Art{x:0;y:0;width:parent.width;height:parent.width;pic:a.art;round:root.browser==10;}
 LibraryText{x:1px;y:parent.width + 7px;width:parent.width - 2px;height:20px;text:a.name;font-weight:550;font-size:13px;horizontal-alignment:root.browser==10 ? center : left;}
 LibraryText{x:1px;y:parent.width + 28px;width:parent.width - 2px;height:18px;text:a.sub;color:Skin.secondary;font-size:13px;horizontal-alignment:root.browser==10 ? center : left;}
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

 songtable:=Rectangle{visible:root.table && root.songs.length>0;x:0;y:82px + parent.offset;width:100%;height:parent.height - parent.offset - (root.chunks>1 ? 120px : 82px);
 // Keep a minimum text budget for the built-in song, artist and album fields.
 property<length> row-width:root.width - root.side - 76px;
 property<length> extra-width:78px;
 property<int> extra:min(root.track-columns.length,max(0,floor((self.row-width - 560px)/self.extra-width)));
 property<length> base:self.row-width - self.extra*self.extra-width;
 for k[i] in ["歌曲","艺人","专辑","时长"]:LibraryText{x:[root.marks>0 ? 83px : 56px,songtable.base*0.39,songtable.base*0.60,songtable.row-width - 105px][i];y:0;height:36px;width:110px;font-size:12px;font-weight:600;color:Skin.secondary;text:k;}
 if self.extra>0:Rectangle{
    y:0;height:36px;
    for col[i] in root.track-columns:LibraryText{
        visible:i<songtable.extra;x:songtable.base - 105px + i*songtable.extra-width;
        width:songtable.extra-width - 8px;font-size:12px;font-weight:600;color:Skin.secondary;text:col.title;
    }
 }
 tableview:=EdgeScroll{edge:31px;property<float> last:root.scroll-test;changed last=>{self.content-y=-max(0px,self.content-height - self.height)*self.last;}x:0;y:38px;height:parent.height - 38px;width:100%;content-height:102px + root.songs.length*Skin.row;
 for song[i] in root.songs:Rectangle{x:0;y:i*Skin.row;width:root.width - root.side - 76px;height:Skin.row;
 // Keep the three nearest rows at either end for smooth scrolling.
 // Off-screen artwork and text need no widgets until they approach the viewport.
 if self.y + tableview.content-y > -212px && self.y + tableview.content-y < tableview.height + 159px:Rectangle{
  property<length> inset:root.marks>0 ? 27px : 0px;
  ListSurface{hovered:hit.has-hover;selected:song.selected;focused:song.focused;still:root.still;inset:56px + parent.inset;}
  Art{x:9px + parent.inset;width:36px;height:36px;pic:song.art;border-radius:6px;}
  if song.active:Rectangle{x:9px + parent.inset;width:36px;height:36px;border-radius:6px;background:#10101477;
   Icon{name:root.playing ? "vol" : "pause";width:16px;height:16px;ink:white;}
  }
  LibraryText{x:56px + parent.inset;width:songtable.base * 0.39 - (song.words ? 92px : 66px) - parent.inset;text:song.title;color:song.active ? Skin.accent : Skin.ink;font-weight:song.active || song.selected ? 600 : 500;font-size:13px;}
  LibraryText{x:songtable.base * 0.39;width:songtable.base * 0.2;text:song.artist;color:Skin.dark ? Skin.secondary : #606068;font-size:13px;}
  LibraryText{x:songtable.base * 0.6;width:songtable.base * 0.4 - 122px;text:song.album;color:Skin.dark ? Skin.secondary : #68686d;font-size:13px;}
  LibraryText{x:parent.width - 105px;width:48px;text:song.sub;color:Skin.secondary;font-size:12px;}
  if songtable.extra>0:Rectangle{
    for col[j] in root.track-columns:Rectangle{
        visible:j<songtable.extra;x:songtable.base - 105px + j*songtable.extra-width;
        width:songtable.extra-width - 8px;height:20px;
        property<string> value:col.field=="format" ? song.file-type : col.field=="number" ? song.num
            : col.field=="plays" ? ""+song.plays : col.field=="favorite" ? (song.fav ? "喜欢" : "")
            : song.words ? "有歌词" : "";
        if col.badge && self.value!="":Rectangle{
            x:0px;width:min(parent.width,extra-label.preferred-width + 14px);
            background:Skin.selected;border-radius:6px;
        }
        extra-label:=LibraryText{x:col.badge ? 7px : 0px;width:parent.width - self.x*2;
            text:parent.value;font-size:12px;font-weight:col.badge ? 600 : 400;color:col.badge ? Skin.detail : Skin.secondary;}
    }
  }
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
   clicked=>{if !root.track-dragging { keys.focus();root.action(self.selection==2 ? "range" : self.selection==1 ? "mark" : root.double-command!="" ? "focus" : "play",song.idx); }}
   double-clicked=>{if root.double-command!="" && self.selection==0 && !root.track-dragging{root.activate-song(song.idx,song.id);}}
  }
  if root.marks>0:Tick{x:9px;checked:song.selected;}
 if song.words:Btn{dark:Skin.dark;x:songtable.base*0.39 - 36px;icon:"lyrics";sz:15px;plain:song.active;muted:!song.active;
 fire=>{keys.focus();if !song.active{root.action("play",song.idx);}root.show-words=true;root.action("listen",0);}}
 Btn{dark:Skin.dark;x:parent.width - 64px;icon:"heart";sz:15px;plain:song.fav;muted:!song.fav;fire=>{root.action("like",song.idx);}}
 Btn{dark:Skin.dark;x:parent.width - 32px;icon:"more";muted:true;accessible-label:"歌曲操作";fire=>{root.open-actions(self.absolute-position.x+self.width,self.absolute-position.y+36px,song.idx);}}
 }
 }
 }
 }
 if (root.table && root.songs.length==0) || (root.grid && root.albums.length==0):Rectangle{x:0;y:108px;width:100%;height:parent.height - 110px;background:root.skin-canvas;
 Icon{y:parent.height/2 - 96px;width:52px;height:52px;ink:#bbbcc1;name:"music";}
 LibraryText{y:parent.height/2 - 30px;height:28px;text:root.query!="" ? "没有符合条件的歌曲" : root.displaying-source ? "拖入歌曲，复制到此文件夹" : "这里还没有音乐";horizontal-alignment:center;font-size:18px;font-weight:700;}
 Btn{dark:Skin.dark;y:parent.height/2 + 16px;text:root.displaying-source ? "添加歌曲" : "添加音乐文件夹";width:150px;red:true;fire=>{if root.displaying-source{root.action("pick-songs",root.collection);}else{root.action("folder",0);}}}
 }
 }
 if root.preferences:Preferences{
  key-names:root.key-names;key-labels:root.key-labels;key-note:root.key-note;recording:root.recording;
  global-keys:root.global-keys;media-keys:root.media-keys;
  configure-key(i)=>{keys.focus();root.configure-key(i);}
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
  addons:root.addons;ui-choices:root.ui-choices;choose-owner(slot,id)=>{root.choose-owner(slot,id);}market-open:root.market-open;addon-notice:root.addon-notice;installing:root.installing;removing <=> root.removing;
  addon-details(id)=>{root.addon-details(id)}
  manage(k,id,host)=>{root.manage(k,id,host);}
  action(k,n)=>{root.action(k,n);}
  named(k,s)=>{root.named(k,s);}
  sources=>{root.show-sources();}
 }
 }
 if root.underlay && root.dock-layout.length>0:GlassPill{
    x:root.dock-x;y:root.dock-y;width:root.dock-w;height:root.dock-h;border-radius:root.dock-h/2;media-coverage:root.art-coverage;flat:root.flat-bar || Skin.material=="solid";
    PluginGrid{x:12px;width:parent.width - 24px;height:100%;compact:true;light:root.over-art;items:root.dock-layout;track:root.current-track;volume:root.volume;position:root.position;
    fire(k,v)=>{root.plugin-action(k,v);} adjust(k,n)=>{root.action(k,n);}}
 }
 GlassPill{media-coverage:root.art-coverage;flat:root.flat-bar || Skin.material=="solid";visible:root.underlay && root.dock-layout.length==0;x:root.dock-x;y:root.dock-y;width:root.dock-w;height:root.dock-h;border-radius:root.dock-h/2;
 Rectangle{border-radius:root.dock-h/2;clip:true;
 TouchArea{scroll-event(e)=>{return root.wall-active ? accept : reject;}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:10px;icon:root.mode-icon;bare:true;accessible-label:"播放顺序 · "+root.mode;fire=>{root.action("mode",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:43px;icon:"prev";sz:20px;fire=>{root.action("next",-1);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:77px;icon:root.playing ? "pause" : "play";sz:22px;fire=>{root.action("toggle",0);keys.focus();}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:111px;icon:"next";sz:20px;fire=>{root.action("next",1);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:144px;icon:"plus";accessible-label:"添加当前歌曲到播放列表";fire=>{root.action("save-now",0);}}
 Rectangle{x:186px;y:3px;width:parent.width - 412px;height:52px;border-radius:7px;clip:true;
 Art{x:0;y:7px;width:38px;height:38px;pic:root.cover;opacity:root.expansion>0.001 ? 0 : 1;}
 T{x:48px;y:2px;height:20px;width:parent.width - 94px;text:root.actual;font-size:13px;font-weight:600;color:root.over-art ? white : root.on-paper ? #0d0e12 : #15161b;}
 T{x:48px;y:20px;height:17px;width:parent.width - 94px;text:root.actual-sub;color:root.over-art ? #fffffff0 : root.on-paper ? #0d0e12d8 : #15161bd8;font-size:12px;font-weight:500;}
 TouchArea{x:0;y:0;width:parent.width - 32px;height:40px;mouse-cursor:pointer;clicked=>{root.action("listen",0);}}
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 33px;y:5px;icon:"heart";plain:root.now-fav;muted:!root.now-fav;sz:16px;fire=>{root.action("like-now",0);}}
 Bar{light:root.over-art;x:48px;y:36px;width:parent.width - 57px;ratio:root.position;ink:#57575d;seek(v)=>{root.action("seek",round(v*1000));}}
 }
 Btn{adaptive:!root.over-art && !root.on-paper;light-ink:root.over-art;x:parent.width - 226px;icon:root.volume==0 ? "mute" : "vol";accessible-label:root.volume==0 ? "取消静音" : "静音";sz:16px;muted:true;fire=>{root.action("mute",0);}}
 Bar{continuous:true;light:root.over-art;x:parent.width - 193px;width:68px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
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
 if root.lyric-lines>0 && root.lyrics-visible:PluginGrid{
    x:parent.width*0.5;y:parent.height*0.14;width:root.text-w;height:parent.height*0.72;opacity:root.expansion;
    light:true;lines:root.lyric-lines;items:root.lyrics-layout;track:root.current-track;volume:root.volume;position:root.position;
    fire(k,v)=>{root.plugin-action(k,v);} adjust(k,n)=>{root.action(k,n);}
 }
 if root.lyric-lines==0:Rectangle{
  // Each cue already has a tight coverage mask. Share the easing clock
  // and fade the masks directly instead of flattening the whole column.
  property<float> reveal:root.lyrics-visible && root.verses.length>0 ? root.expansion : 0;
  x:parent.width*0.50 + 2px + 18px*(1 - self.reveal);y:0;width:root.text-w;height:100%;
  visible:self.reveal>0.001;
  animate reveal{duration:root.still || root.verses.length==0 ? 0ms : 215ms;easing:ease-out;}
  for line in root.verses:Image{opacity:parent.reveal;x:parent.width * line.left;y:parent.height * line.top;width:parent.width * line.span;height:parent.height * line.extent;source:line.pic;colorize:root.flat-bar ? transparent : white;image-fit:fill;}
  TouchArea{enabled:root.lyrics-visible;mouse-cursor:pointer;
    changed has-hover=>{if !self.has-hover{root.reader("leave",0);}}
    pointer-event(e)=>{
      if e.kind==PointerEventKind.move && self.has-hover {root.reader("move",self.mouse-y/1px);}
      if root.line-commands && e.kind==PointerEventKind.up && e.button==PointerEventButton.right{
        keys.focus();root.command-x=self.absolute-position.x + self.mouse-x + 254px;root.command-y=self.absolute-position.y + self.mouse-y;
        root.reader("context",self.mouse-y/1px);
      }
    }
    clicked=>{root.reader("click",self.mouse-y/1px);}
    scroll-event(e)=>{root.reader("scroll",e.delta-y/1px);return accept;}
  }
 }
 Rectangle{
 x:root.center-x*root.expansion + (root.dock-x + 205px)*(1 - root.expansion) - self.width/2;
 y:root.artwork-y*root.expansion + (root.dock-y + root.dock-h/2)*(1 - root.expansion) - self.height/2;
 property<float> strength:root.playing ? 1 : 0.732;
 animate strength{duration:root.still ? 0ms : 480ms;easing:cubic-bezier(0.21,0.84,0.17,1);}
 width:root.deck-w*self.strength*root.expansion + 38px*(1 - root.expansion);
 height:self.width;
 border-radius:root.deck-w*0.026;background:#ffffff0c;
 drop-shadow-blur:self.width*0.095;drop-shadow-offset-y:self.width*0.035;drop-shadow-color:root.playing ? #00000052 : #00000027;
 if root.cover-lines>0 && root.expansion>0.5:PluginGrid{
    width:100%;height:100%;light:true;lines:root.cover-lines;items:root.cover-layout;track:root.current-track;volume:root.volume;position:root.position;
    fire(k,v)=>{root.plugin-action(k,v);} adjust(k,n)=>{root.action(k,n);}
 }
 if (root.cover-lines==0 || root.expansion<=0.5) && root.large-art.width>0:Art{width:100%;height:100%;pic:root.large-art;border-radius:parent.border-radius;}
 if root.cover-lines==0 && root.outgoing.width>0 && root.dissolve<1:Art{width:100%;height:100%;pic:root.outgoing;border-radius:parent.border-radius;opacity:1 - root.dissolve;}
 if root.cover-lines==0 && root.large-art.width==0:Icon{name:"music";width:47%;height:47%;ink:#ffffff26;}
 if root.cover-lines==0:TouchArea{mouse-cursor:pointer;clicked=>{root.toggle-words();}}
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
 opacity:root.hover-zone==2 ? root.expansion : 0;
 animate opacity{duration:root.still ? 0ms : 190ms;easing:ease-out;}
 width:root.volume-menu ? 196px : 46px;height:42px;
 animate width{duration:root.still ? 0ms : 220ms;easing:cubic-bezier(0.21,0.78,0.22,1);}
 TouchArea{}
 if root.volume-menu && volume-pill.width>66px:Rail{x:18px;width:max(1px,parent.width - 64px);ratio:root.volume;size:6px;mini:true;seek(v)=>{root.action("volume",round(v*100));}}
 Transport{x:parent.width - 44px;icon:root.volume==0 ? "mute" : "vol";inset:3px;size:18px;accessible-label:root.volume-menu ? "收起音量" : "展开音量";fire=>{root.volume-menu=!root.volume-menu;}}
 }
 GlassControl{flat:root.flat-bar;opacity:root.hover-zone==3 ? root.expansion : 0;
 animate opacity{duration:root.still ? 0ms : 190ms;easing:ease-out;}
 x:parent.width - self.width - 14px;y:parent.height - 56px;width:!root.can-read ? 48px : root.has-translation && !root.panel && root.show-words ? 132px : 90px;
 animate width{duration:root.still ? 0ms : 195ms;easing:ease-out;}height:44px;
 if root.has-translation && !root.panel && root.show-words:Transport{x:3px;inset:3px;icon:"translate";selected:root.translation;fire=>{root.action("translation",0);}}
 Transport{x:root.can-read ? parent.width - 87px : 3px;inset:3px;icon:"queue";selected:root.panel;fire=>{root.action("panel",0);}}
 if root.can-read:Transport{x:parent.width - 45px;inset:3px;icon:root.has-lyrics ? "lyrics" : "plus";selected:root.show-words && root.has-lyrics && !root.panel;fire=>{root.toggle-words();}}
 }
 if !root.full-screen && !root.can-read:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:154px;text:"获取歌词插件";icon:"plugin";white:true;plain:true;fire=>{root.action("page",15);}}
 if !root.full-screen && root.can-read && !root.has-lyrics && !root.matching:Btn{opacity:root.expansion;x:root.center-x - self.width/2;y:parent.height*0.844;width:158px;text:"选择本地歌词";icon:"plus";white:true;plain:true;fire=>{root.action("attach",0);}}
 if !root.full-screen && root.can-read && !root.has-lyrics && !root.matching && root.sheet-note!="":T{x:root.center-x - self.width/2;y:parent.height*0.897;height:25px;width:root.deck-w;text:root.sheet-note;horizontal-alignment:center;font-size:13px;color:#ffffffb8;opacity:root.expansion;}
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
    if root.lyric-tools:Rectangle{x:0;y:0;opacity:root.show-sheet*root.show-sheet;
     Btn{x:12px;y:13px;width:78px;white:true;plain:true;icon:"back";text:"返回";fire=>{root.lyric-tools=false;root.confirm-clear=false;}}
     T{x:92px;y:12px;height:36px;width:90px;text:"歌词管理";font-weight:700;font-size:16px;color:white;horizontal-alignment:center;}
     T{x:20px;y:54px;height:26px;width:root.menu-width - 40px;text:root.actual;horizontal-alignment:center;font-size:13px;color:#ffffffbb;}
     Rectangle{x:22px;y:91px;width:root.menu-width - 44px;height:1px;background:#ffffff26;}
     for label[i] in [root.attached ? "解除手动绑定" : "重新读取本地歌词","从歌词源重新获取","仅补译文",root.song-paused ? "恢复自动匹配" : "暂停此曲自动匹配",root.confirm-clear ? "确认清除下载缓存" : "清除下载缓存"]:Rectangle{
       property<bool> available:root.lyric-tool-ready && !root.cache-loading && (i==0 || (i==3 && root.can-pause-lyrics) || (i==1 && !root.attached && root.can-fetch-lyrics) || (i==2 && root.can-supplement) || (i==4 && root.song-cached && !root.attached));
       x:10px;y:102px + i*45px;width:root.menu-width - 20px;height:44px;border-radius:18px;background:tool.has-hover && self.available ? #ffffff24 : transparent;opacity:self.available ? 1 : 0.4;
       Icon{x:16px;name:["lyrics","repeat","translate",root.song-paused ? "play" : "pause","minus"][i];ink:white;width:17px;height:17px;}
       T{x:47px;text:label;color:white;font-size:15px;font-weight:600;}
       tool:=TouchArea{enabled:parent.available;mouse-cursor:pointer;clicked=>{
          if i==4 && !root.confirm-clear {root.confirm-clear=true;} else {
            root.song-menu=false;
            root.action(["reload","fetch-song-lyrics","supplement-song-lyrics",root.song-paused ? "resume-song-lyrics" : "pause-song-lyrics","clear-song-lyrics"][i],0);
          }
       }}
     }
     Rectangle{x:22px;y:337px;width:root.menu-width - 44px;height:1px;background:#ffffff26;}
     T{x:22px;y:349px;width:root.menu-width - 44px;height:60px;text:root.confirm-clear ? "仅清除下载缓存，保留手动编辑。\n自动匹配设置不变。" : root.attached ? "已绑定本地歌词。\n解除绑定后可自动匹配。" : !root.can-pause-lyrics ? "此曲缺少可用的匹配信息。" : !root.can-fetch-lyrics ? "联网匹配需在设置中\n安装并授权歌词来源。" : root.song-paused ? "此曲已暂停自动匹配。\n仍可手动获取一次。" : "清除缓存后，下次播放时重新匹配。\n暂停仅对此曲生效。";font-size:12px;color:#ffffffbd;horizontal-alignment:center;}
     if root.confirm-clear:Btn{x:22px;y:411px;width:root.menu-width - 44px;plain:true;white:true;text:"取消";fire=>{root.confirm-clear=false;}}
     if !root.confirm-clear:T{x:17px;y:411px;width:root.menu-width - 34px;height:32px;font-size:12px;color:#ffffffbc;horizontal-alignment:center;text:root.sheet-note;}
    }
    if !root.lyric-tools:Rectangle{x:0;y:0;opacity:root.show-sheet*root.show-sheet;
     for label[i] in [root.now-fav ? "取消喜欢" : "喜欢歌曲","选择本地歌词","歌词管理…",root.crisp ? "恢复背景行虚化" : "让所有歌词清晰",root.still ? "开启动画" : "减少动态效果"]:Rectangle{
       visible:root.can-read || i==0 || i==4;
       x:10px;y:11px + (root.can-read ? i : i/4)*43px;width:root.menu-width - 20px;height:42px;border-radius:18px;background:entry.has-hover ? #ffffff24 : transparent;
       Icon{x:16px;name:["heart","lyrics","repeat","grid","settings"][i];ink:white;width:17px;height:17px;}
       T{x:47px;text:label;color:white;font-size:15px;font-weight:600;}
       entry:=TouchArea{mouse-cursor:pointer;clicked=>{if i==2 {root.action("song-lyrics",0);} else {root.song-menu=false;root.action(["like-now","attach","song-lyrics","crisp","motion"][i],0);}}}
     }
     Btn{x:18px;y:root.can-read ? 411px : 146px;width:root.menu-width - 36px;white:true;plain:true;icon:"plus";text:"添加到播放列表…";fire=>{root.song-menu=false;root.action("save-now",0);}}
     if root.player-commands:Btn{x:18px;y:(root.can-read ? 457px : 192px) + (root.widgets-player ? 46px : 0px);width:root.menu-width - 36px;white:true;plain:true;icon:"plugin";text:"插件命令";fire=>{root.song-menu=false;keys.focus();root.command-x=root.width/2;root.command-y=root.height/2;root.command-menu("player");}}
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
 property<bool> embedded:root.page==2;
 property<bool> dark:self.embedded || Skin.dark;
 x:root.panel ? root.q-left : root.page==2 ? root.q-left + 50px : root.width + 30px;
 opacity:root.panel ? 1 : 0;
 visible:self.opacity>0.001;
 animate opacity{duration:root.still ? 0ms : 210ms;easing:ease-out;}
 y:root.q-top;width:root.q-width;height:root.q-height;
 animate x{duration:root.still ? 0ms : 320ms;easing:cubic-bezier(0.19,0.86,0.22,1);}
 // The queue replaces lyrics in the player. Only a floating queue over
 // the library needs a second surface and backdrop filtering.
 if !queue-card.embedded:Sheet{
  solid:root.flat-bar;depth:24px;border-radius:24px;
 }
 TouchArea{}
 T{x:21px;y:14px;height:36px;text:"播放队列";font-size:20px;font-weight:700;color:queue-card.embedded ? white : Skin.ink;}
 if root.queue-commands:Btn{x:parent.width - 178px;y:16px;width:30px;icon:"more";accessible-label:"队列扩展命令";white:queue-card.embedded;fire=>{
    keys.focus();root.command-x=self.absolute-position.x+self.width;root.command-y=self.absolute-position.y+36px;root.command-menu("queue");
 }}
 Btn{x:parent.width - 152px;y:16px;text:"管理队列";plain:true;white:queue-card.embedded;fire=>{root.panel=false;root.named("list","播放队列");}}
 Btn{x:parent.width - 50px;y:16px;icon:"close";white:queue-card.embedded;fire=>{root.panel=false;}}
 if root.queue-count>0:Btn{x:parent.width - 124px;y:43px;width:106px;text:"全部加入…";plain:true;white:queue-card.embedded;fire=>{root.action("save-queue",0);}}
 T{x:22px;y:51px;width:parent.width - 146px;height:22px;text:root.queue-count==0 ? "播放歌曲后会显示在这里" : (root.playing ? "正在播放" : "已暂停")+"   ·   "+(root.cursor+1)+" / "+root.queue-count;color:queue-card.embedded ? #ffffffc8 : Skin.secondary;font-size:13px;}
 Rectangle{x:20px;y:77px;height:1px;width:parent.width - 40px;background:queue-card.embedded ? #ffffff30 : Skin.divider;}
 queue-scroll:=EdgeScroll{edge:12px;dark:queue-card.dark;x:12px;y:86px;width:parent.width - 24px;height:parent.height - 104px;content-height:root.queue-count*58px;
 scrolled=>{root.queue-window();}
 for entry[i] in root.upcoming:Rectangle{
 property<int> pos:root.queue-first + i;
 property<bool> current:self.pos==root.cursor;
 x:0;y:self.pos*58px;width:root.q-width - 40px;height:55px;border-radius:13px;
 background:self.current ? (queue-card.embedded ? #ffffff29 : Skin.press-wash) : q.has-hover ? (queue-card.embedded ? #ffffff12 : Skin.wash) : transparent;
 animate background{duration:140ms;}
 Art{x:8px;width:39px;height:39px;pic:entry.art;border-radius:6px;}
 T{x:58px;y:6px;width:parent.width - 129px;height:23px;text:entry.name;font-weight:600;color:queue-card.embedded ? white : Skin.ink;}
 T{x:58px;y:28px;width:parent.width - 129px;height:20px;text:entry.sub;font-size:12px;color:queue-card.embedded ? #ffffffc8 : Skin.secondary;}
 Rectangle{visible:!parent.current && parent.pos + 1 < root.queue-count && parent.pos + 1 != root.cursor;x:58px;y:54px;width:parent.width - 64px;height:1px;background:queue-card.embedded ? #ffffff23 : Skin.divider;}
 if self.current || q.has-hover:Icon{x:parent.width - 28px;width:15px;height:15px;name:parent.current && root.playing && !q.has-hover ? "vol" : "play";ink:queue-card.embedded ? white : Skin.accent;}
 q:=TouchArea{mouse-cursor:pointer;clicked=>{root.action("queued",parent.pos);}}
 Btn{x:parent.width - 68px;y:11px;icon:"plus";accessible-label:"添加到播放列表";plain:true;white:queue-card.embedded;fire=>{root.action("save-slot",parent.pos);}}
 }
 }
 }
if page==4:Rectangle{
 Image{source:root.ambient;width:100%;height:100%;image-fit:ImageFit.cover;}
 Rectangle{background:Skin.dark ? #141417d2 : #ffffffca;}
 Art{x:16px;y:root.chrome ? 41px : (parent.height - self.height)/2;width:root.chrome ? min(98px,parent.height - 54px) : 98px;height:self.width;pic:root.cover;}
 if root.chrome:TitleStrip{immediate:root.direct-drag;grab=>{root.drag-window();}x:6px;y:6px;width:parent.width - 92px;height:54px;zoom=>{root.zoom-window();}}
 T{x:130px;y:root.mini-header-center - self.height/2;height:26px;width:parent.width - (root.mini-commands ? 254px : 218px);text:root.actual;font-size:16px;font-weight:700;}
 T{x:130px;y:39px;height:31px;width:parent.width - (root.mini-secondary!="" ? 193px : 158px);
   text:root.mini-caption;
   color:Skin.ink;font-size:18px;font-weight:root.mini-line=="" ? 400 : 500;}
 if root.mini-secondary!="":Btn{x:parent.width - 58px;y:40px;width:36px;height:29px;plain:true;bare:true;
  text:root.mini-translated ? "译" : "原";accessible-label:root.mini-translated ? "显示原文" : "显示译文";
  fire=>{root.mini-translated=!root.mini-translated;}}
 Bar{light:Skin.dark;x:130px;y:76px;width:parent.width - 158px;ratio:root.position;seek(v)=>{root.action("seek",round(v*1000));}}
 if root.mini-commands:Btn{x:parent.width - 120px;y:root.mini-header-center - self.height/2;icon:"plugin";bare:true;accessible-label:"插件命令";fire=>{keys.focus();root.command-x=root.width - 16px;root.command-y=10px;root.command-menu("mini");}}
 Btn{x:parent.width - 82px;y:root.mini-header-center - self.height/2;icon:"pin";bare:true;accent:root.mini-pinned;accessible-label:root.mini-pinned ? "取消置顶" : "窗口置顶";fire=>{root.mini-pinned=!root.mini-pinned;}}
 Btn{x:parent.width - 44px;y:root.mini-header-center - self.height/2;accessible-label:"还原窗口";icon:"mini";fire=>{root.action("restore",0);}}
 for k[i] in ["prev",root.playing ? "pause" : "play","next"]:Btn{x:128px + i*45px;y:parent.height - 45px;icon:k;fire=>{root.action(i==1 ? "toggle" : "next",i - 1);}}
 Btn{x:263px;y:parent.height - 45px;icon:root.mode-icon;bare:true;accessible-label:"播放顺序 · "+root.mode;fire=>{root.action("mode",0);}}
 Btn{x:308px;y:parent.height - 45px;icon:"plus";accessible-label:"添加到播放列表";fire=>{root.action("restore",0);root.action("save-now",0);}}
 Btn{x:parent.width - 178px;y:parent.height - 44px;icon:root.volume==0 ? "mute" : "vol";accessible-label:root.volume==0 ? "取消静音" : "静音";sz:16px;muted:true;fire=>{root.action("mute",0);}}
 Bar{light:Skin.dark;continuous:true;x:parent.width - 140px;y:parent.height - 36px;width:106px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 }
 if root.inspector!="" && root.page==15:Rectangle{
  background:#10101632;TouchArea{clicked=>{root.inspector="";}}
  Sheet{width:486px;height:184px + 45px*root.domains.length;TouchArea{}
    T{x:24px;y:22px;height:31px;width:parent.width - 82px;font-size:19px;font-weight:700;text:root.permission-title;}
    Btn{x:parent.width - 52px;y:20px;icon:"close";fire=>{root.inspector="";}}
    T{x:24px;y:58px;width:parent.width - 48px;height:58px;color:Skin.detail;text:root.permission-text;wrap:word-wrap;}
    for domain[i] in root.domains:Rectangle{x:24px;y:122px + i*45px;width:parent.width - 48px;height:45px;
      Rectangle{y:0;height:1px;background:Skin.divider;}
      T{x:0;y:domain.sources=="" ? 0px : 3px;height:domain.sources=="" ? 45px : 21px;width:parent.width - 112px;font-weight:600;text:domain.host;}
      if domain.sources!="":T{x:0;y:23px;height:18px;width:parent.width - 112px;font-size:12px;color:Skin.detail;text:domain.sources;}
      Btn{x:parent.width - 98px;width:98px;text:domain.allowed ? "撤销授权" : "允许访问";red:!domain.allowed;fire=>{root.manage(domain.allowed ? "revoke" : "grant",root.inspector,domain.host);}}
    }
    T{x:24px;y:parent.height - 51px;height:36px;width:parent.width - 48px;color:Skin.secondary;font-size:12px;text:"可随时撤销权限。重新安装后需再次授权。";}
  }
 }
 if root.status!="":Rectangle{x:root.content-left + 15px;y:parent.height - 146px;width:parent.width - root.content-left - 30px;height:40px;background:#313135;border-radius:7px;
 T{x:12px;width:parent.width - 54px;color:white;text:root.status;}
 Btn{x:parent.width - 38px;icon:"close";white:true;fire=>{root.action("clear",0);}}}
 if root.create:Rectangle{
  opacity:root.modal;background:#16162233;
  TouchArea{clicked=>{root.create=false;keys.focus();}}
  list-editor:=Sheet{
   property<bool> deleting:root.editor=="delete";
   property<bool> adding:root.editor=="save" || root.editor=="batch" || root.editor=="marked";
   property<length> choices:!self.adding || root.editable-lists.length==0 ? 0px : 39px + min(4,root.editable-lists.length)*36px;
   width:424px;height:(self.deleting ? 194px : 218px) + self.choices;
   y:(parent.height - self.height)/2 + (1 - root.modal)*14px;
   TouchArea{}
   T{x:25px;y:20px;width:parent.width - 50px;height:30px;font-size:19px;font-weight:650;
     text:parent.deleting ? "删除播放列表？" : root.editor=="rename" ? "重命名播放列表" : root.editor=="smart" ? "新建智能播放列表" : parent.adding ? "添加到播放列表" : "新建播放列表";}
   if self.deleting:T{x:25px;y:59px;height:58px;width:parent.width - 50px;wrap:word-wrap;
     text:"只删除「"+root.group+"」这个列表。资料库和磁盘中的歌曲都会保留。";color:Skin.detail;}
   if !self.deleting:Rectangle{
    x:24px;y:54px;width:376px;height:92px + parent.choices;
    T{y:0px;height:23px;width:100%;color:Skin.detail;font-size:13px;
     text:list-editor.adding ? root.playlist-source : root.editor=="smart" ? "筛选条件  "+root.query : root.editor=="rename" ? root.group : "给播放列表取个名字";}
    editor-field:=Field{x:0px;y:35px;height:36px;width:100%;
        hint:list-editor.adding ? "输入新名称，或选择下方的列表" : "播放列表名称";
        text <=> root.target;
        edited(text)=>{root.form-error="";}
        dismiss=>{root.create=false;keys.focus();}
        accepted=>{root.submit-list();}
    }
    init=>{editor-field.begin();}
    if root.form-error!="":T{y:73px;height:21px;color:Skin.danger;font-size:12px;text:root.form-error;}
    if parent.choices>0px:Rectangle{x:0px;y:95px;width:100%;height:list-editor.choices;
        T{y:0px;height:22px;text:"已有播放列表";color:Skin.secondary;font-size:12px;font-weight:600;}
        EdgeScroll{x:0px;y:26px;width:100%;height:parent.height - 26px;content-height:root.editable-lists.length*36px;
            for list[i] in root.editable-lists:Rectangle{x:0px;y:i*36px;width:356px;height:35px;border-radius:9px;
                background:pick.has-hover || root.target==list ? Skin.selected : transparent;
                Icon{x:9px;name:"list";ink:Skin.accent;}
                T{x:39px;width:parent.width - 72px;text:list;}
                if root.target==list:Icon{x:parent.width - 27px;name:"check";ink:Skin.accent;}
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
  action-sheet:=Sheet{
   compact:true;immersive:root.page==2;
   width:264px;height:min(root.height - 28px,55px + root.command-items.length*37px);
   x:clamp(root.command-x - self.width,12px,root.width - self.width - 12px);
   y:clamp(root.command-y,14px,root.height - self.height - 14px) + (1 - root.modal)*6px;
   TouchArea{}
   T{x:18px;y:11px;height:24px;width:parent.width - 35px;font-size:13px;font-weight:600;color:action-sheet.detail;text:root.menu-title;}
   Rectangle{x:14px;y:39px;width:parent.width - 28px;height:1px;background:action-sheet.rule;}
   EdgeScroll{x:0px;y:45px;width:100%;height:parent.height - 55px;content-height:root.command-items.length*37px;
   property<int> index:root.menu-cursor;
   changed index=>{if self.index>=0 {self.content-y=clamp(self.content-y, -self.index*37px, self.height - (self.index+1)*37px);}}
   for item[i] in root.command-items:Rectangle{
    x:7px;y:i*37px;width:parent.width - 14px;height:35px;border-radius:11px;
    property<bool> danger:item.key=="delete" || item.key=="remove" || item.key=="unqueue";
    accessible-role:button;accessible-label:item.label;accessible-action-default=>{root.run-command(item.key);}
    background:option.pressed ? (action-sheet.deep ? #ffffff24 : Skin.press-wash) : option.has-hover || root.menu-cursor==i ? (action-sheet.deep ? #ffffff14 : Skin.wash) : transparent;
    if item.split && i>0:Rectangle{x:7px;y:-2px;width:parent.width - 14px;height:1px;background:action-sheet.rule;}
    Icon{x:11px;name:item.icon;ink:parent.danger ? Skin.danger : action-sheet.ink;width:17px;height:17px;}
    T{x:41px;width:parent.width - 53px;text:item.label;color:parent.danger ? Skin.danger : action-sheet.ink;font-size:14px;}
    option:=TouchArea{mouse-cursor:pointer;moved=>{root.menu-cursor=-1;}clicked=>{root.run-command(item.key);}}
   }}
  }
 }
 if root.widget-key!="":Rectangle{
  property<bool> entered:false;
  property<float> phase:self.entered || root.still || Skin.motion=="none" ? 1 : 0;
  animate phase{duration:root.still ? 0ms : Skin.motion-ms*1ms;easing:ease-out;}
  Timer{interval:1ms;running:!parent.entered;triggered=>{parent.entered=true;}}
  background:#0d0b1a45;TouchArea{clicked=>{root.widget-key="";}}
  widget-sheet:=Sheet{immersive:root.page==2 && root.widget-lines==0;width:root.widget-page ? min(940px,root.width - 68px) : 478px;height:root.widget-page ? root.height - 70px : min(root.height - 48px,258px + root.widget-lines*92px + root.widget-rows.length*36px + (root.widget-choices.length>1 ? 43px : 0px));
   property<float> travel:Skin.motion=="spring" ? (1 - parent.phase)*Math.cos(parent.phase*245deg) : Skin.motion=="slide" ? 1 - parent.phase : 0;
   x:(parent.width - self.width)/2;y:(parent.height - self.height)/2 + 22px*self.travel;
   opacity:parent.phase;
   border-radius:max(19px,Skin.plugin-radius);depth:Skin.plugin-shadow;base:root.skin-canvas;
   TouchArea{}
   Icon{x:26px;y:23px;width:19px;height:19px;ink:widget-sheet.detail;name:"plugin";}
   T{x:54px;y:18px;height:30px;width:300px;text:root.widget-owner;font-size:13px;font-weight:600;color:widget-sheet.detail;}
   Btn{dark:widget-sheet.deep;x:parent.width - 53px;y:17px;icon:"close";fire=>{root.widget-key="";}}
   if root.widget-choices.length>1:ScrollView{x:23px;y:54px;width:parent.width - 46px;height:42px;content-width:root.widget-choices.length*145px;vertical-scrollbar-policy:always-off;
    for which[i] in root.widget-choices:Btn{dark:widget-sheet.deep;x:i*145px;y:0;width:136px;chosen:which.key==root.widget-key;text:which.title;fire=>{root.widget(root.widget-target,which.key);}}
   }
   EdgeScroll{x:26px;y:root.widget-choices.length>1 ? 104px : 61px;width:parent.width - 52px;height:parent.height - self.y - 80px;content-height:96px + root.widget-lines*92px + root.widget-rows.length*36px;
    T{x:0;y:0;height:36px;width:100%;font-size:22px;font-weight:700;color:widget-sheet.ink;text:root.widget-title;}
    T{x:0;y:41px;height:50px;vertical-alignment:top;width:100%;color:widget-sheet.detail;wrap:word-wrap;text:root.widget-summary;}
    if root.widget-lines>0:PluginGrid{
        x:0;y:86px;width:100%;height:root.widget-lines*92px;lines:root.widget-lines;
        items:root.widget-blocks;panel:true;track:root.current-track;volume:root.volume;position:root.position;
    fire(k,v)=>{root.plugin-action(k,v);} adjust(k,n)=>{root.action(k,n);}
    }
    for row[i] in root.widget-rows:Rectangle{x:0;y:96px + root.widget-lines*92px + i*36px;height:36px;width:100%;
     Rectangle{y:0;height:1px;background:widget-sheet.rule;}
     T{x:0;width:107px;color:widget-sheet.detail;text:row.label;}
     T{x:118px;width:parent.width - 118px;horizontal-alignment:right;font-weight:600;color:widget-sheet.ink;text:row.value;}
    }
   }
   widget-buttons:=ScrollView{x:24px;y:parent.height - 62px;height:54px;width:parent.width - 48px;content-width:max(self.width,root.widget-actions.length*142px);vertical-scrollbar-policy:always-off;
    for action[i] in root.widget-actions:Btn{dark:widget-sheet.deep;
        x:root.widget-actions.length<=3 ? widget-buttons.width - 114px - i*126px : i*142px;
        y:3px;width:root.widget-actions.length<=3 ? 114px : 136px;red:i==0;text:action;fire=>{root.choose-widget(i);}}
   }
  }
 }
 if root.track-dragging:Rectangle{
  x:clamp(root.track-x + 12px,6px,root.width - self.width - 6px);y:clamp(root.track-y + 12px,6px,root.height - 46px);
  width:root.track-target>=0 ? 184px : 118px;height:36px;
  border-radius:18px;backdrop-blur:9px;background:Skin.lens;border-width:0.8px;border-color:Skin.divider;
  drop-shadow-color:#15152b29;drop-shadow-blur:12px;drop-shadow-offset-y:4px;
  Icon{x:12px;name:"plus";width:15px;height:15px;ink:#228958;}
  T{x:32px;width:parent.width - 42px;text:root.track-target>=0 ? "复制到 " + root.sources[root.track-target].name : root.drag-number + " 首歌曲";font-size:13px;font-weight:600;}
 }
 if root.drop-folder>=-1 && root.underlay:Rectangle{
  x:root.side + 18px;y:18px;width:parent.width - root.side - 36px;height:parent.height - 36px;
  border-radius:18px;background:Skin.lens;border-width:2px;border-color:Skin.accent;
  Rectangle{width:min(parent.width - 42px,462px);height:144px;border-radius:22px;background:Skin.panel;drop-shadow-color:#2521301c;drop-shadow-blur:23px;drop-shadow-offset-y:8px;
   Icon{y:22px;width:34px;height:34px;name:"folder";ink:#e9244a;}
   T{x:18px;y:62px;height:30px;width:parent.width - 36px;horizontal-alignment:center;text:root.drop-folder>=0 ? "复制到「" + root.sources[root.drop-folder].name + "」" : "松开后选择目标文件夹";font-size:19px;font-weight:700;}
   T{y:94px;height:24px;horizontal-alignment:center;text:"原文件会保留在原处";font-size:13px;color:Skin.secondary;}
  }
 }
 if root.source-dialog!=0:Rectangle{
  opacity:root.modal;background:#1919213b;
  TouchArea{clicked=>{root.action("cancel-source",0);}}
  if root.source-dialog==1 || root.source-dialog==2:Sheet{
   property<bool> choose:root.source-dialog==2;
   width:596px;height:min(root.height - 110px,176px + max(1,root.sources.length)*64px);
   y:(parent.height - self.height)/2 + (1 - root.modal)*20px;
   TouchArea{}
   T{x:26px;y:18px;width:parent.width - 78px;height:34px;text:parent.choose ? "复制 " + root.copy-count + " 首歌曲到…" : "音乐文件夹";font-size:21px;font-weight:700;}
   Btn{x:parent.width - 52px;y:19px;icon:"close";fire=>{root.action("cancel-source",0);}}
   T{x:26px;y:55px;height:24px;width:parent.width - 52px;font-size:13px;color:Skin.secondary;text:parent.choose ? "保留原文件，同名的不同歌曲会自动另存。" : "每个文件夹对应一个集合，全部歌曲会汇总所有集合。";}
   if root.sources.length==0:T{y:98px;height:38px;horizontal-alignment:center;color:Skin.secondary;text:"尚未添加音乐文件夹";}
   EdgeScroll{x:18px;y:90px;height:parent.height - 158px;width:parent.width - 36px;content-height:root.sources.length*64px;
    for item[i] in root.sources:Rectangle{x:0;y:i*64px;height:62px;width:549px;border-radius:11px;background:open-folder.has-hover ? Skin.hover : root.collection==i && root.source-dialog==1 ? Skin.selected : transparent;
     Icon{x:11px;name:"folder";width:23px;height:23px;ink:#e9244b;}
     T{x:48px;y:9px;height:22px;width:parent.width - 222px;text:item.name + "   ·   " + item.count + " 首";font-size:14px;font-weight:600;}
     T{x:48px;y:32px;height:20px;width:parent.width - 221px;text:item.path;color:Skin.secondary;font-size:12px;}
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
  if root.source-dialog==3:Sheet{
   width:458px;height:222px;
   TouchArea{}
   T{x:25px;y:22px;height:33px;width:parent.width - 50px;font-weight:700;font-size:19px;text:"移除「" + root.detach-name + "」？";}
   T{x:25px;y:56px;height:23px;width:parent.width - 50px;color:Skin.secondary;font-size:13px;text:root.detach-path;}
   T{x:25px;y:86px;height:54px;width:parent.width - 50px;wrap:word-wrap;color:Skin.detail;text:"只从播放器移除这个集合。磁盘上的歌曲、封面和歌词都会保留，之后可以重新添加。";}
   Btn{x:209px;y:165px;text:"取消";fire=>{root.source-dialog=1;}}
   Btn{x:311px;y:165px;width:122px;text:"移除集合";red:true;fire=>{root.source-dialog=0;root.named("detach",root.detach-path);}}
  }
 }
 if root.source-open:Rectangle {
  background:#0d112237;
  TouchArea{clicked=>{root.source-command("close",0,"");}}
  Sheet{
    x:(parent.width - self.width)/2;y:(parent.height - self.height)/2;
    width:min(574px,parent.width - 40px);height:min(524px,parent.height - 72px);
    TouchArea{}
    Btn{x:14px;y:16px;width:60px;text:"返回";fire=>{root.source-command("back",0,"");}}
    T{x:84px;y:16px;height:32px;width:parent.width - 215px;font-size:18px;font-weight:700;text:root.source-title;}
    if root.source-connected:Btn{x:parent.width - 135px;y:16px;width:70px;text:"断开";fire=>{root.source-command("logout",0,"");}}
    Btn{x:parent.width - 51px;y:16px;icon:"close";fire=>{root.source-command("close",0,"");}}
    T{x:23px;y:57px;height:30px;width:parent.width - 46px;font-size:13px;color:Skin.detail;text:root.source-note;}
    if root.source-auth:Image{width:220px;height:220px;x:(parent.width - self.width)/2;y:107px;source:root.source-code;image-rendering:pixelated;}
    if !root.source-auth && root.source-question=="":EdgeScroll{
     x:13px;y:94px;width:parent.width - 26px;height:parent.height - 150px;content-height:root.source-items.length*51px;
     for item[i] in root.source-items:Rectangle{
      y:i*51px;height:49px;width:parent.width - 10px;
      background:area.has-hover ? Skin.hover : transparent;border-radius:10px;
      T{x:14px;y:item.detail=="" ? 12px : 4px;width:parent.width - 166px;height:24px;font-weight:600;text:item.title;}
      T{x:14px;y:26px;width:parent.width - 166px;height:19px;font-size:12px;color:Skin.secondary;text:item.detail;}
      area:=TouchArea{enabled:!root.source-busy;mouse-cursor:pointer;clicked=>{root.source-command("select",i,"");}}
      if item.account:Btn{x:parent.width - 84px;y:9px;width:72px;height:30px;text:"断开";fire=>{root.source-command("disconnect",i,"");}}
     }
    }
  }
 }
 if root.wall-chrome:GlassPill {
  x:18px;y:17px;width:84px;height:38px;border-radius:19px;
  flat:root.flat-bar || Skin.material=="solid";media-coverage:1;
  TouchArea{scroll-event(e)=>{return accept;}}
 }
 if root.chrome:WindowLights {
  x:root.wall-chrome ? 30px : 13px;
  y:root.wall-chrome ? 23px : root.page==4 ? root.mini-header-center - self.height/2 : 17px;
  focused:root.window-focused; zoomed:root.maximized; mini:root.page==4; reduced:root.still;
  dismiss=>{root.close();} minimize=>{root.action("minimize",0);} zoom=>{root.zoom-window();}
 }
}
}
