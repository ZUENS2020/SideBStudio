slint::slint! {
import { ScrollView, AboutSlint } from "std-widgets.slint";
export struct Row { num:string, title:string, artist:string, sub:string, idx:int, selected:bool, art:image, album:string, active:bool, fav:bool }
export struct Tile { name:string, sub:string, art:image, index:int }
component T inherits Text {
 color:#202023; font-size:14px; font-family:"Microsoft YaHei UI";vertical-alignment:center;overflow:elide;
}
component Icon inherits Image {
 in property<string> name;
 in property<color> ink:#242428;
 width:18px;height:18px;colorize:ink;image-fit:contain;
 source:name=="music" ? @image-url("icons/music.svg") :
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
 width: text=="" ? 32px : 92px;height:32px;border-radius:7px;
 background:red ? (hit.has-hover ? #d8193d : #ec264b) : hit.has-hover ? #00000010 : plain || text=="" ? transparent : #efeff1;
 if icon!="":Icon{x:root.text=="" ? (parent.width - self.width)/2 : 13px;width:root.sz;height:root.sz;name:root.icon;ink:root.red || root.white ? #fff : root.muted ? #89898f : root.plain ? #e52346 : #28282b;}
 if text!="":T{x:root.icon=="" ? 0px : 21px;width:parent.width - self.x;text:root.text;font-size:13px;font-weight:600;horizontal-alignment:center;color:root.red || root.white ? #fff : root.plain ? #e52346 : #333336;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Nav inherits Rectangle {
 in property<string> title;
 in property<string> icon;
 in property<bool> active;
 callback fire();
 height:36px;border-radius:7px;background:active ? #e4e4e7 : hit.has-hover ? #ebebed : transparent;
 Icon{x:13px;name:root.icon;ink:#ea2549;width:18px;height:18px;}
 T{x:43px;width:parent.width - 50px;text:root.title;font-weight:root.active ? 600 : 400;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Field inherits Rectangle {
 height:33px;background:#ffffff;border-radius:7px;border-width:1px;border-color:input.has-focus ? #ec3155 : #dedee1;
 in property<string> hint;
 in property<bool> search;
 in-out property<string> text <=> input.text;
 callback edited(string); callback accepted;
 if search:Icon {x:9px;name:"search";ink:#808086;width:15px;height:15px;}
 T{x:input.x;width:input.width;color:#929298;font-size:13px;text:input.text=="" ? root.hint : "";}
 input:=TextInput {x:root.search ? 31px : 10px;width:parent.width - self.x - 23px;height:100%;vertical-alignment:center;color:#241f2a;single-line:true;font-size:14px;edited=>{root.edited(self.text);}accepted=>{root.accepted();}}
 if text!="":Btn {x:parent.width - 24px;width:22px;icon:"close";sz:14px;muted:true;fire=>{root.text="";root.edited("");}}
}
component Bar inherits Rectangle {
 in property<float> ratio;
 in property<color> ink:#77777d;
 callback seek(float);
 height:16px;
 Rectangle {height:4px;border-radius:2px;background:#dcdce0;}
 Rectangle {x:0;height:4px;border-radius:2px;width:parent.width * root.ratio;background:root.ink;}
 Rectangle {x:parent.width * root.ratio - 5px;width:10px;height:10px;border-radius:5px;background:white;border-width:1px;border-color:#c9c9cd;}
 TouchArea{mouse-cursor:pointer;moved=>{if self.pressed {root.seek(clamp(self.mouse-x / self.width,0,1));}}clicked=>{root.seek(clamp(self.mouse-x/self.width,0,1));}}
}
component Art inherits Rectangle {
 in property<image> pic;
 in property<bool> round;
 border-radius:round ? self.width/2 : 7px;clip:true;background:#eeeef0;
 if pic.width==0:Icon {name:"music";width:36%;height:36%;ink:#bcbcc0;}
 if pic.width>0:Image {source:root.pic;width:100%;height:100%;image-fit:cover;}
 Rectangle {border-width:1px;border-color:#0000000b;border-radius:parent.border-radius;}
}
export component Studio inherits Window {
 title:"Side B";preferred-width:1180px;preferred-height:758px;
 min-width:page==4 ? 520px : 930px;min-height:page==4 ? 114px : 610px;background:#fff;
 in property<[Row]> songs;
 in property<[Tile]> albums;
 in property<[string]> lists;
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
 in property<string> timing;
 in property<string> mode;
 in property<string> group;
 in property<string> count;
 in property<string> status;
 in property<string> lyric;
 in property<string> adjacent;
 in property<float> position;
 in property<float> volume;
 in property<bool> playing;
 in property<bool> favorite;
 in property<bool> now-fav;
 in property<string> heading;
 in property<string> subtitle;
 in property<int> chunk;
 in property<int> chunks;
 in-out property<int> page:0;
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
 if e.text==" "{root.action("toggle",0);return accept;}
 if e.text==Key.DownArrow{root.action("step",1);return accept;}
 if e.text==Key.UpArrow{root.action("step",-1);return accept;}
 if e.text==Key.Return{root.action("enter",0);return accept;}
 if e.text==Key.Escape{if root.create{root.create=false;}else if root.drawer{root.drawer=false;}else{root.action("back",0);}return accept;}
 if e.text==Key.RightArrow{root.action("next",1);return accept;}
 if e.text==Key.LeftArrow{root.action("next",-1);return accept;}
 return reject;}}
 if page!=4:Rectangle{x:0;y:0;width:root.side;height:100%;background:#f4f4f6;
 Rectangle{x:parent.width - 1px;width:1px;background:#dedee0;}
 Rectangle{x:21px;y:21px;width:29px;height:29px;border-radius:7px;background:@linear-gradient(150deg,#ff5471,#e71b40);Icon{name:"music";ink:white;width:21px;height:21px;}}
 T{x:59px;y:17px;height:36px;text:"Side B";font-family:"Segoe UI";font-weight:800;font-size:22px;letter-spacing:-0.6px;}
 Field{x:15px;y:69px;width:parent.width - 30px;search:true;hint:"搜索";text <=> root.query;edited(s)=>{root.named("search",s);}accepted=>{root.action("enter",0);keys.focus();}}
 ScrollView{x:8px;y:119px;width:parent.width - 16px;height:parent.height - 180px;content-height:365px + max(0,root.lists.length - 6)*37px;horizontal-scrollbar-policy:always-off;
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
 if page!=4:Rectangle{x:root.side;y:0;width:parent.width - root.side;height:77px;background:#fdfdfd;
 Rectangle{y:parent.height - 1px;height:1px;background:#dfdfe3;}
 Btn{x:12px;icon:"shuffle";muted:root.mode!="随机播放";plain:root.mode=="随机播放";fire=>{root.action("shuffle",0);}}
 Btn{x:48px;icon:"prev";sz:20px;fire=>{root.action("next",-1);}}
 Btn{x:85px;icon:root.playing ? "pause" : "play";sz:25px;fire=>{root.action("toggle",0);keys.focus();}}
 Btn{x:122px;icon:"next";sz:20px;fire=>{root.action("next",1);}}
 Btn{x:158px;icon:"repeat";muted:root.mode!="单曲循环";plain:root.mode=="单曲循环";fire=>{root.action("repeat",0);}}
 Rectangle{x:201px;y:11px;width:parent.width - 449px;height:54px;border-radius:7px;background:#f1f1f4;clip:true;
 Art{x:0;y:0;width:54px;height:54px;pic:root.cover;}
 T{x:64px;y:4px;height:21px;width:parent.width - 102px;text:root.actual;font-size:13px;font-weight:700;horizontal-alignment:center;}
 T{x:64px;y:24px;height:17px;width:parent.width - 102px;text:root.actual-sub;color:#727277;font-size:11px;horizontal-alignment:center;}
 TouchArea{x:0;y:0;width:parent.width - 32px;height:40px;mouse-cursor:pointer;clicked=>{root.action("page",2);}}
 Btn{x:parent.width - 33px;y:5px;icon:"heart";plain:root.now-fav;muted:!root.now-fav;sz:16px;fire=>{root.action("like-now",0);}}
 Bar{x:62px;y:38px;width:parent.width - 74px;ratio:root.position;ink:#e62b4d;seek(v)=>{root.action("seek",round(v*1000));}}
 }
 Btn{x:parent.width - 242px;icon:"vol";sz:16px;muted:true;fire=>{root.action("mute",0);}}
 Bar{x:parent.width - 207px;width:80px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 Btn{x:parent.width - 114px;icon:"lyrics";plain:root.page==2;fire=>{root.action("page",2);}}
 Btn{x:parent.width - 79px;icon:"queue";plain:root.group=="播放队列"&&root.page==1;fire=>{root.named("list","播放队列");}}
 Btn{x:parent.width - 44px;icon:"mini";fire=>{root.action("page",4);}}
 }
 if page!=4:Rectangle{x:root.side + 31px;y:95px;width:parent.width - root.side - 62px;height:parent.height - 104px;
 if root.grid || root.table:Rectangle{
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
 gridview:=ScrollView{x:0;y:0;height:100%;width:100%;horizontal-scrollbar-policy:always-off;content-height:ceil(root.albums.length/root.columns)*(root.w + 73px);
 for a[i] in root.albums:Rectangle{
 x:mod(i,root.columns)*(root.w + 20px);y:floor(i/root.columns)*(root.w + 73px);
 width:root.w;height:self.width + 64px;
 Art{x:0;y:0;width:parent.width;height:parent.width;pic:a.art;round:root.page==10;}
 T{x:1px;y:parent.width + 7px;width:parent.width - 2px;height:20px;text:a.name;font-weight:600;font-size:14px;horizontal-alignment:root.page==10 ? center : left;}
 T{x:1px;y:parent.width + 28px;width:parent.width - 2px;height:18px;text:a.sub;color:#848489;font-size:13px;horizontal-alignment:root.page==10 ? center : left;}
 card:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("album",i);}}
 if card.has-hover || playhit.has-hover:Rectangle{x:0;y:0;width:parent.width;height:parent.width;border-radius:root.page==10 ? self.width/2 : 7px;background:#0000002b;}
 playhit:=TouchArea{x:parent.width - 50px;y:parent.width - 50px;width:42px;height:42px;mouse-cursor:pointer;
 if playhit.has-hover || card.has-hover:Rectangle{width:36px;height:36px;border-radius:18px;background:#fffffff0;Icon{name:"play";ink:#ec264b;}}
 clicked=>{root.action("tile-play",i);}}
 }
 }
 }

 if root.table:Rectangle{x:0;y:82px + parent.offset;width:100%;height:parent.height - parent.offset - (root.chunks>1 ? 120px : 82px);
 for k[i] in ["歌曲","艺人","专辑","时长"]:T{x:[56px,parent.width * 0.39,parent.width * 0.60,parent.width - 115px][i];y:0;height:36px;width:110px;font-size:12px;font-weight:600;color:#737378;text:k;}
 ScrollView{x:0;y:38px;height:parent.height - 38px;width:100%;content-height:root.songs.length*53px;horizontal-scrollbar-policy:always-off;
 for song[i] in root.songs:Rectangle{x:0;y:i*53px;width:root.width - root.side - 76px;height:53px;border-radius:6px;background:song.selected ? #fce6ea : hit.has-hover ? #f0f0f3 : mod(i,2)==0 ? #f8f8fa : #fff;
 Art{x:8px;width:36px;height:36px;pic:song.art;}
 T{x:56px;width:parent.width * 0.39 - 66px;text:song.title;color:song.active ? #e12349 : #222225;font-weight:600;font-size:13px;}
 T{x:parent.width * 0.39;width:parent.width * 0.2;text:song.artist;color:#68686d;font-size:13px;}
 T{x:parent.width * 0.6;width:parent.width * 0.4 - 122px;text:song.album;color:#68686d;font-size:13px;}
 T{x:parent.width - 105px;width:48px;text:song.sub;color:#737378;font-size:12px;}
 hit:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.action("play",song.idx);}}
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
 if root.page==2:Rectangle{
 T{x:0;y:0;height:50px;text:"正在播放";font-weight:800;font-size:27px;}
 Btn{x:parent.width - 92px;y:9px;text:"全屏";fire=>{root.action("full",0);}}
 Art{x:0;y:parent.height/2 - self.width/2 - 36px;width:min(parent.height - 213px,parent.width * 0.46);height:self.width;pic:root.cover;}
 T{x:0;y:parent.height/2 + min(parent.height - 213px,parent.width * 0.46)/2 - 22px;width:parent.width * 0.46;height:32px;text:root.actual;font-size:21px;font-weight:700;}
 T{x:0;y:parent.height/2 + min(parent.height - 213px,parent.width * 0.46)/2 + 12px;width:parent.width * 0.46;height:23px;text:root.actual-sub;color:#e22246;}
 T{x:0;y:parent.height - 72px;width:parent.width * 0.46;height:21px;text:root.timing;color:#828288;font-size:12px;}
 T{x:parent.width * 0.53;y:parent.height * 0.24;width:45%;height:162px;text:root.lyric;wrap:word-wrap;font-size:root.lyric=="暂无歌词" ? 18px : 24px;color:root.lyric=="暂无歌词" ? #909097 : #202023;font-weight:700;}
 T{x:parent.width * 0.53;y:parent.height * 0.24 + 170px;width:45%;height:88px;text:root.adjacent;color:#96969b;font-size:19px;wrap:word-wrap;TouchArea{mouse-cursor:pointer;clicked=>{root.action("jump",0);}}}
 for s[i] in ["歌词提前",root.delay,"歌词延后"]:Btn{x:parent.width * 0.53 + i*100px;y:parent.height - 82px;text:s;fire=>{root.action("delay",100 - i*100);}}
 }
 if root.page==3 || (root.page>=5 && root.page<=8):Rectangle{
 T{x:0;y:0;height:48px;text:"设置";font-size:28px;font-weight:800;}
 for k[i] in ["均衡器","音频输出","脚本","VST3","关于"]:Btn{x:i*106px;y:62px;text:k;red:[3,8,6,7,5][i]==root.page;fire=>{root.action("page",[3,8,6,7,5][i]);}}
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
 T{x:0;y:0;height:36px;text:"Side B   0.2.0";font-size:22px;font-weight:700;}
 T{x:0;y:45px;width:100%;height:98px;text:"本地资料库 · Windows 64 位\nCtrl + Alt + J / K / L    上一首、播放暂停、下一首\n搜索支持 artist:、album:、ext:、plays>=、sec>=，用 & 和 | 组合条件。";}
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
 if page==4:Rectangle{
 Art{x:16px;width:98px;height:98px;pic:root.cover;}
 T{x:130px;y:12px;height:25px;width:parent.width - 178px;text:root.actual;font-size:16px;font-weight:700;}
 T{x:130px;y:39px;height:21px;width:parent.width - 179px;text:root.actual-sub;color:#858589;}
 Bar{x:130px;y:64px;width:parent.width - 158px;ratio:root.position;seek(v)=>{root.action("seek",round(v*1000));}}
 Btn{x:parent.width - 44px;y:10px;icon:"mini";fire=>{root.action("page",0);}}
 for k[i] in ["prev",root.playing ? "pause" : "play","next"]:Btn{x:128px + i*45px;y:parent.height - 45px;icon:k;fire=>{root.action(i==1 ? "toggle" : "next",i - 1);}}
 Bar{x:parent.width - 140px;y:parent.height - 36px;width:106px;ratio:root.volume;seek(v)=>{root.action("volume",round(v*100));}}
 }
 if root.status!="":Rectangle{x:root.side + 15px;y:parent.height - 45px;width:parent.width - root.side - 30px;height:40px;background:#313135;border-radius:7px;
 T{x:12px;width:parent.width - 54px;color:white;text:root.status;}
 Btn{x:parent.width - 38px;icon:"close";white:true;fire=>{root.action("clear",0);}}}
 if root.create:Rectangle{background:#00000035;TouchArea{clicked=>{root.create=false;}}
 Rectangle{width:408px;height:190px;background:white;border-radius:14px;TouchArea{}
 T{x:24px;y:19px;width:330px;height:32px;font-size:19px;font-weight:700;text:"新建播放列表";}
 Field{x:24px;y:70px;width:360px;hint:"播放列表名称";text <=> root.target;accepted=>{root.named("create",root.target);root.create=false;keys.focus();}}
 Btn{x:192px;y:133px;text:"取消";fire=>{root.create=false;}}
 Btn{x:292px;y:133px;text:"创建";red:true;fire=>{root.named("create",root.target);root.create=false;keys.focus();}}
 }}
 if root.drawer:Rectangle{background:#00000035;TouchArea{clicked=>{root.drawer=false;}}
 Rectangle{width:440px;height:472px;background:white;border-radius:14px;TouchArea{}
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
