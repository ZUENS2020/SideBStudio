slint::slint! {
import { ScrollView, AboutSlint } from "std-widgets.slint";
export struct Row { num:string, title:string, artist:string, sub:string, idx:int, selected:bool }
component Label inherits Text {
 color:#ff4d75; font-size:14px; font-family:"Microsoft YaHei UI"; vertical-alignment:center; overflow:elide;
}
component Field inherits Rectangle {
 height:32px;background:#ebe7c4;
 in property<string> placeholder-text;
 in-out property<string> text <=> input.text;
 callback edited(string);
 callback accepted;
 Text {x:8px;width:parent.width - 16px;vertical-alignment:center;color:#827561;font-size:13px;text:input.text=="" ? root.placeholder-text : "";}
 input:=TextInput {x:8px;width:parent.width - 16px;height:100%;vertical-alignment:center;color:#241f2a;single-line:true;font-size:14px;edited=>{root.edited(self.text);}accepted=>{root.accepted();}}
}
component KeyButton inherits Rectangle {
 in property<string> text;
 in property<bool> active;
 in property<bool> dark;
 callback fire();
 width:100px;height:32px;
 background:active ? #191521 : area.has-hover ? #ff5079 : transparent;
 Label {text:root.text;font-weight:700;horizontal-alignment:center;font-size:13px;color:root.active || area.has-hover || root.dark ? #fff9df : #f3466c;}
 area:=TouchArea {mouse-cursor:pointer;clicked=>{root.fire();}}
}
component Bar inherits Rectangle {
 in property<float> ratio;
 in property<color> ink:#ff5079;
 callback seek(float);
 height:22px;
 Rectangle {height:3px;background:#a79a903d;}
 Rectangle {x:0;height:3px;width:parent.width * root.ratio;background:root.ink;}
 Rectangle {x:parent.width * root.ratio - 4px; width:8px;height:11px;background:root.ink;}
 TouchArea {mouse-cursor:pointer; moved=>{if self.pressed {root.seek(clamp(self.mouse-x / self.width,0,1));}} clicked=>{root.seek(clamp(self.mouse-x / self.width,0,1));}}
}
export component Studio inherits Window {
 title:"SIDE B   /   Local music"; preferred-width:1120px;preferred-height:690px;
 min-width:root.page == 4 ? 520px : 940px; min-height:root.page == 4 ? 142px : 610px;
 background:night ? #221c35 : #f8f7d6;
 in property<[Row]> songs;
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
 in-out property<int> page:0;
 in-out property<string> target;
 in-out property<string> query;
 in-out property<float> shift;
 in-out property<float> sweep:1;
 in-out property<int> direction;
 in-out property<bool> drawer;
 in-out property<bool> confirm-delete;
 in-out property<bool> reduced;
 property<bool> night:page == 2 || page == 3;
 callback action(string,int);
 callback named(string,string);
 callback point(float,float);
 forward-focus:keys;
 keys:=FocusScope {
 key-pressed(event)=>{
 if event.text == " " {root.action("toggle",0);return accept;}
 if event.text == Key.DownArrow {root.action("step",1);return accept;}
 if event.text == Key.UpArrow {root.action("step",-1);return accept;}
 if event.text == Key.Return {root.action("enter",0);return accept;}
 if event.text == Key.Escape {root.drawer=false;root.action("page",0);return accept;}
 if event.text == Key.RightArrow {root.action("next",1);return accept;}
 if event.text == Key.LeftArrow {root.action("next",-1);return accept;}
 return reject;}
 }
 if root.page != 4: Rectangle {
 x:0;y:0;width:100%;height:64px;
 Rectangle {x:0;y:0;width:156px;height:55px;background:#ff5079;
 Text {text:"SIDE B";font-family:"Arial";font-weight:900;font-size:26px;letter-spacing:1px;color:#fff9dc;horizontal-alignment:center;vertical-alignment:center;}}
 for tab[i] in ["SELECT","LIBRARY","ON AIR","SYSTEM"]: KeyButton {x:175px + i * 105px;y:12px;text:tab;dark:root.night;active:root.page==i;fire=>{root.drawer=false;root.action("page",i);keys.focus();}}
 KeyButton {x:parent.width - 320px;y:12px;text:"ABOUT";dark:root.night;fire=>{root.action("page",5);}}
 KeyButton {x:parent.width - 212px;y:12px;text:"↘   MINI";dark:root.night;fire=>{root.action("page",4);}}
 KeyButton {x:parent.width - 112px;y:12px;text:"×   退出";dark:root.night;fire=>{root.action("quit",0);}}
 }
 if root.page == 0 || root.page == 1: Rectangle {
 x:0;y:64px;width:100%;height:root.height - 159px;clip:true;
 if root.page==0:Text {x:parent.width * 0.54;y:-60px;text:"SONG";color:#1e152719;font-family:"Arial";font-weight:900;font-size:142px;letter-spacing:8px;}
 if root.page==0:Text {x:12px;y:parent.height - 94px;text:"SELECT";color:#1e152714;font-family:"Arial";font-weight:900;font-size:120px;letter-spacing:8px;}
 KeyButton {x:18px;y:3px;width:171px;text:"+    " + root.group;active:root.drawer;fire=>{root.drawer=!root.drawer;keys.focus();}}
 Field {x:202px;y:4px;width:236px;placeholder-text:"搜索歌曲 / 艺术家 / 专辑";text <=> root.query;edited(v)=>{root.named("search",v);}accepted=>{root.action("enter",0);keys.focus();}}
 Label {x:452px;y:3px;height:34px;width:100px;text:root.count;font-weight:700;}
 if root.page==1:KeyButton{x:parent.width - 284px;y:4px;width:138px;text:"+ 添加音乐目录";fire=>{root.action("folder",0);}}
 if root.page==1:KeyButton{x:parent.width - 144px;y:4px;width:116px;text:"重新扫描";fire=>{root.action("scan",0);}}
 stage:=Rectangle{
 x:root.drawer ? 224px : 0px;y:50px;width:parent.width - self.x;height:parent.height - 50px;clip:true;
 animate x {duration:root.reduced ? 0ms : 190ms;easing:ease-out;}
 property<length> line: (self.height - 62px) / 6;
 property<length> extent:root.page==0 ? self.width * 0.55 : self.width;
 for item[i] in root.songs: Rectangle {
 property<float> emphasis:item.selected ? root.sweep : i==2 - root.direction ? max(0,1 - root.sweep * 1.65) : 0;
 x:12px;y:(i + root.shift) * stage.line;width:stage.extent - 20px;height:stage.line;
 background:touch.has-hover ? #ff507912 : transparent;
 Label {x:0px;width:16%;text:item.num;font-family:"Arial";font-weight:900;horizontal-alignment:center;font-size: (item.idx > 998 ? 16px : 22px) + parent.emphasis * (item.idx > 998 ? 3px : 14px);}
 caption:=Label {x:parent.width * 0.17;y:0;height:100%;width:root.page==1 ? 38% : 80%;text:"";}
 Rectangle {x:caption.x;y:parent.height/2 - 18px;width:parent.emphasis * min(title.preferred-width + 22px,caption.width);height:36px;background:#19151c;}
 title:=Label {x:caption.x + 7px;width:caption.width - 14px;text:"//  " + item.title;font-size:17px + parent.emphasis*4px;font-weight:item.selected ? 800 : 500;letter-spacing:item.selected ? 1.6px : 1px;color:parent.emphasis > 0.65 ? #fff9dd : #f74b72;}
 if root.page==0 && stage.line >= 62px:Label{x:parent.width * 0.17 + 8px;y:parent.height/2 + 17px;width:70%;height:14px;text:item.artist;font-size:10px;color:item.selected ? #9e695e : #b69080;letter-spacing:1px;}
 if root.page==1:Label {x:parent.width * 0.56;width:26%;text:item.artist;color:#827565;}
 if root.page==1:Label {x:parent.width * 0.84;width:15%;text:item.sub;color:#827565;}
 touch:=TouchArea {mouse-cursor:pointer;moved=>{if root.page==0{root.point(self.mouse-x/self.width - 1,(i+self.mouse-y/self.height)/3 - 1);}}clicked=>{root.action("play",item.idx);keys.focus();}scroll-event(e)=>{root.action("step",e.delta-y < 0 ? 1 : -1);return accept;}}
 }
 if root.songs.length==0:Label{x:30px;y:100px;width:45%;height:40px;text:"没有匹配歌曲   /   在 LIBRARY 添加音乐目录";}
 if root.page==0: Rectangle {
 x:parent.width * 0.55;y:0;width:45%;height:parent.height - 40px;
 Image {x:0;y:parent.height * -0.04;source:root.cover;width:100%;height:92%;image-fit:contain;}
 Label {x:parent.width * 0.05;width:90%;y:parent.height * 0.84;height:27px;text:root.current;font-size:18px;font-weight:800;color:#25202c;horizontal-alignment:center;}
 Label {x:parent.width * 0.05;width:90%;y:parent.height * 0.84 + 28px;height:22px;text:root.artist;color:#958c78;horizontal-alignment:center;}
 TouchArea {mouse-cursor:pointer;moved=>{root.point(self.mouse-x/self.width,self.mouse-y/self.height*2 - 1);}scroll-event(e)=>{root.action("step",e.delta-y < 0 ? 1 : -1);return accept;}clicked=>{root.drawer=!root.drawer;}}
 }
 KeyButton {x:18px;y:parent.height - 44px;text:root.favorite ? "♥ 已收藏" : "♡ 收藏";fire=>{root.action("fav",0);}}
 KeyButton {x:118px;y:parent.height - 44px;width:110px;text:"+ 播放队列";fire=>{root.action("add",0);}}
 KeyButton {x:228px;y:parent.height - 44px;text:"+ 歌单";fire=>{root.drawer=true;}}
 if root.page == 1:KeyButton {x:450px;y:parent.height - 44px;text:"下一首播放";fire=>{root.named("insert","");}}
 if root.page == 1:KeyButton {x:340px;y:parent.height - 44px;text:"移出歌单";fire=>{root.named(root.group=="播放队列" ? "unqueue" : "remove",root.group);}}
 }
 if root.drawer:Rectangle {x:10px;y:50px;width:211px;height:parent.height - 55px;background:#f2edc8;
 ScrollView {x:6px;y:4px;width:198px;height:parent.height - 211px;content-height:root.lists.length * 36px;
 for k[i] in root.lists:KeyButton{x:0;y:i*36px;width:172px;text:k;active:root.group==k;fire=>{root.confirm-delete=false;root.named("list",k);keys.focus();}}}
 Field{x:10px;y:parent.height - 202px;width:187px;placeholder-text:"新建或输入已有歌单名";text <=> root.target;}
 KeyButton{x:5px;y:parent.height - 167px;width:195px;text:"+ 将选中歌曲加入歌单";fire=>{root.named("save",root.target);keys.focus();}}
 for op[j] in ["保存筛选","批量加入","重命名","删除歌单","上移","下移","导入","导出"]:KeyButton{
 x:5px + mod(j,2)*100px;y:parent.height - 132px + floor(j/2)*32px;width:100px;text:j==3 && root.confirm-delete ? "确认删除" : op;
 fire=>{if j==3 && !root.confirm-delete{root.confirm-delete=true;}else{root.confirm-delete=false;root.named(["smart","batch","rename","delete","up","down","import","export"][j],root.target);} keys.focus();}}

 }
 }
 if root.page==2:Rectangle{x:0;y:64px;width:100%;height:root.height - 170px;clip:true;
 for n[i] in 8:Rectangle{x:0;y:i*10px + parent.height * 0.62;height:1px;width:100%;background:#fb527526;}
 Path{x:0;y:parent.height * 0.35;width:100%;height:parent.height * 0.62;fill:#352a50;commands:"M 0 140 L 65 140 L 65 85 L 98 85 L 98 117 L 160 117 L 160 10 L 185 10 L 185 105 L 264 105 L 264 93 L 325 93 L 325 145 L 430 145 L 430 98 L 472 98 L 472 48 L 505 48 L 505 171 L 595 171 L 595 90 L 620 90 L 620 150 L 730 150 L 730 109 L 765 109 L 765 84 L 802 84 L 802 140 L 870 140 L 870 5 L 934 5 L 934 85 L 1000 85 L 1000 260 L 0 260 Z";}
 for ix[i] in 21:Rectangle{x:i*parent.width / 21;y:parent.height * 0.78;height:3px;width:12px;background:mod(i,3)==1 ? #fa4e73 : #947e9a;}
 Text{x:parent.width * 0.03;y:0;text:"ON AIR";font-size:144px;font-weight:900;color:#ffffff0c;}
 Image{x:parent.width * 0.02;y:0;width:46%;height:98%;source:root.cover;image-fit:contain;}
 Label{x:parent.width * 0.51;y:parent.height * 0.18;width:46%;height:30px;text:"●   LIVE     /     SIDE B";letter-spacing:4px;}
 Label{x:parent.width * 0.51;y:parent.height * 0.3;width:46%;height:54px;text:root.actual;font-size:32px;font-weight:800;color:#fff6d2;}
 Label{x:parent.width * 0.51;y:parent.height * 0.43;width:46%;height:28px;text:root.actual-sub;color:#9bdcc9;}
 Label{x:parent.width * 0.51;y:parent.height * 0.6;width:46%;height:90px;text:root.lyric;wrap:word-wrap;font-size:23px;color:#fff6d2;}
 Label{x:parent.width * 0.51;y:parent.height * 0.82;width:46%;height:42px;text:root.adjacent;color:#aaa1c0;TouchArea{mouse-cursor:pointer;clicked=>{root.action("jump",0);}}}
 KeyButton{x:parent.width * 0.51;y:0;dark:true;text:"歌词 –";fire=>{root.action("delay",-100);}} KeyButton{x:parent.width * 0.51 + 100px;y:0;text:root.delay;active:true;fire=>{root.action("delay",0);}} KeyButton{x:parent.width * 0.51 + 200px;y:0;text:"歌词 +";dark:true;fire=>{root.action("delay",100);}} KeyButton{x:parent.width - 114px;y:0;text:"全屏";dark:true;fire=>{root.action("full",0);}}
 }
 if root.page==3:Rectangle{x:parent.width * 0.05;y:90px;width:90%;height:root.height - 220px;
 Label{x:0;y:0;height:58px;text:"BACKSTAGE    /    10 BAND EQ";font-size:30px;font-weight:900;letter-spacing:2px;}
 for value[i] in root.eq: Rectangle{x:i * parent.width * 0.1;y:parent.height * 0.19;height:62%;width:9%;background:#342d4a;
 Label{y:0;height:33px;text:value+" dB";horizontal-alignment:center;color:#fffad6;}
 Rectangle {y:41px;width:3px;height:parent.height - 84px;background:#161220;}
 Rectangle {y:36px + (parent.height - 84px)*(12 - value)/24;height:10px;width:60%;background:#ff547c;}
 Label {y:parent.height - 38px;height:30px;text:["31","62","125","250","500","1k","2k","4k","8k","16k"][i];horizontal-alignment:center;color:#9bdcc9;}
 TouchArea {moved=>{if self.pressed {root.action("eq",i*100+round(24*clamp((self.mouse-y - 41px)/(self.height - 84px),0,1)));}}clicked=>{root.action("eq",i*100+round(24*clamp((self.mouse-y - 41px)/(self.height - 84px),0,1)));}}
 }
 KeyButton{x:0;y:parent.height * 0.87;text:"重置 EQ";active:true;fire=>{root.action("flat",0);}}
 KeyButton{x:400px;y:parent.height * 0.87;text:"VST3";dark:true;fire=>{root.action("page",7);}}
 KeyButton{x:292px;y:parent.height * 0.87;text:"SCRIPTS";dark:true;fire=>{root.action("page",6);}}
 KeyButton{x:120px;y:parent.height * 0.87;width:160px;text:root.reduced ? "动效  /  减少" : "动效  /  标准";dark:true;fire=>{root.reduced=!root.reduced;}}
 KeyButton{x:510px;y:parent.height * 0.87;text:"OUTPUT";dark:true;fire=>{root.action("page",8);}}
 }
 if root.page==8:Rectangle{x:parent.width * 0.05;y:80px;width:90%;height:parent.height - 180px;
 Label{x:0;y:0;height:60px;text:"AUDIO    /    OUTPUT";font-size:30px;font-weight:900;}
 KeyButton{x:0;y:75px;width:300px;active:root.device=="";text:"系统默认输出";fire=>{root.named("device","");}}
 Label{x:310px;y:75px;height:32px;text:"下次开始播放时切换";color:#796a66;}
 ScrollView{x:0;y:123px;width:100%;height:parent.height - 200px;content-height:root.devices.length * 42px;
 for device[i] in root.devices:KeyButton{x:0;y:i*42px;width:600px;height:38px;active:root.device==device;text:device;fire=>{root.named("device",device);}}}
 KeyButton{x:0;y:parent.height - 54px;text:"–   减速";fire=>{root.action("speed",-1);}}
 KeyButton{x:105px;y:parent.height - 54px;active:true;text:root.speed;fire=>{root.action("speed",0);}}
 KeyButton{x:210px;y:parent.height - 54px;text:"+   加速";fire=>{root.action("speed",1);}}
 }
 if root.page==7:Rectangle{x:parent.width * 0.05;y:80px;width:90%;height:parent.height - 180px;
 Label{x:0;y:0;height:60px;text:"STEREO    /    VST3";font-size:30px;font-weight:900;}
 Label{x:0;y:62px;height:30px;width:100%;text:"将 x64 VST3 放入程序目录下的 effects。选择单个效果器，从下次开始播放时生效。";color:#66596b;}
 KeyButton{x:0;y:104px;width:300px;active:root.chosen=="";text:"BYPASS    /    关闭音效";fire=>{root.named("effect","");}}
 ScrollView{x:0;y:158px;width:100%;height:parent.height - 170px;content-height:root.effects.length * 53px;
 for effect[i] in root.effects:KeyButton{x:0;y:i*53px;width:360px;height:46px;active:root.chosen==effect;text:effect;fire=>{root.named("effect",effect);}}}
 }
 if root.page==6:Rectangle{x:parent.width * 0.05;y:80px;width:90%;height:parent.height - 180px;
 Label{x:0;y:0;height:60px;text:"OFFLINE   /   SCRIPT RACK";font-size:30px;font-weight:900;}
 Label{x:0;y:62px;height:30px;width:100%;text:"单击运行一次。脚本接收预览曲目信息和 EQ，可修改搜索条件及均衡器。默认禁网。";color:#66596b;}
 ScrollView{x:0;y:106px;width:100%;height:parent.height - 120px;content-height:root.scripts.length * 53px;
 for script[i] in root.scripts:KeyButton{x:0;y:i*53px;width:360px;height:46px;active:true;text:script+"     /    RUN";fire=>{root.named("script",script);}}}
 }
 if root.page==5:Rectangle{x:80px;y:95px;width:parent.width - 160px;height:parent.height - 210px;background:#20192f;
 Label{x:44px;y:24px;width:60%;height:58px;font-size:32px;font-weight:900;text:"SIDE B     /     0.1.0";}
 Label{x:44px;y:100px;width:90%;height:200px;color:#fff9dc;text:"本地播放器    //    WINDOWS  x64\n\n滚轮预览，单击播放。Ctrl + Alt + J / K / L 控制上首、播放、下首。\n\n搜索支持 artist:、album:、ext:、plays>=、sec>=。用 & 和 | 连接条件。\n\n点击左上角歌单按钮，输入名称并保存筛选，创建智能歌单。";}
 AboutSlint{x:parent.width - 320px;y:parent.height - 130px;width:300px;height:115px;}
 }
 if root.page==4:KeyButton{x:8px;y:4px;text:"↖   展开";fire=>{root.action("page",0);}}
 if root.page==4:Label{x:120px;y:4px;width:parent.width - 128px;height:32px;text:root.actual;font-weight:700;}
 Rectangle {x:0;y:parent.height - 88px;width:100%;height:88px;background:#ff5079;
 if root.page!=4:Path {x:parent.width - 130px;y:-74px;width:130px;height:75px;fill:#ff5079;commands:"M 0 74 L 130 0 L 130 75 Z";}
 if root.page!=4:Text {x:parent.width - 70px;y:-31px;text:"RADIO";color:#321933;font-weight:900;letter-spacing:1px;}
 Bar{x:15px;y:0;width:parent.width - 30px;ratio:root.position;ink:#fff9da;seek(v)=>{root.action("seek",round(v*1000));}}
 if root.page!=4:Label{x:20px;y:23px;width:parent.width - 525px;height:26px;text:root.status!="" ? root.status : "RADIO    //    "+root.actual;color:#fff9df;font-size:17px;font-weight:800;}
 if root.page!=4:Label{x:20px;y:50px;width:parent.width - 525px;height:24px;text:root.timing+"      "+root.actual-sub;color:#fff7de;font-size:12px;}
 KeyButton{x:parent.width - 505px;y:30px;width:66px;text:"PREV";dark:true;fire=>{root.action("next",-1);}}
 KeyButton{x:parent.width - 440px;y:30px;width:80px;text:root.playing ? "PAUSE" : "PLAY";active:true;fire=>{root.action("toggle",0);keys.focus();}}
 KeyButton{x:parent.width - 360px;y:30px;width:66px;text:"NEXT";dark:true;fire=>{root.action("next",1);}}
 KeyButton{x:parent.width - 296px;y:30px;width:95px;text:root.mode;dark:true;fire=>{root.action("mode",0);}}
 Label{x:parent.width - 188px;y:30px;width:56px;height:32px;text:"VOL "+round(root.volume*100);color:#fff9dc;font-size:11px;}
 Bar{x:parent.width - 126px;y:35px;width:104px;ratio:root.volume;ink:#fff9dc;seek(v)=>{root.action("volume",round(v*100));}}
 }
}
}
