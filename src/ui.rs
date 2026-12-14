slint::slint! {
#[edition = "1.19"]
import { ListView, ScrollView } from "std-widgets.slint";

export struct Song { id:int, name:string, author:string, length:string }
export struct Addon { id:string, title:string, version:string, detail:string, kind:string, enabled:bool, problem:string, active:bool, network:bool }
export struct Access { host:string, granted:bool }

component Label inherits Text {
    font-size:14px; color:#202024; vertical-alignment:center; overflow:elide;
}
component Glyph inherits Image {
    in property<string> name;
    in property<color> ink:#262528;
    width:18px;height:self.width;image-fit:contain;colorize:ink;
    source: name=="folder" ? @image-url("icons/folder.svg") :
            name=="plugin" ? @image-url("icons/plugin.svg") :
            name=="rescan" ? @image-url("icons/rescan.svg") :
            name=="sound" ? @image-url("icons/sound.svg") :
            name=="play" ? @image-url("icons/play.svg") :
            name=="pause" ? @image-url("icons/pause.svg") :
            name=="next" ? @image-url("icons/next.svg") :
            name=="prev" ? @image-url("icons/prev.svg") :
            name=="vol" ? @image-url("icons/vol.svg") :
            name=="music" ? @image-url("icons/music.svg") :
            name=="back" ? @image-url("icons/back.svg") :
            name=="plus" ? @image-url("icons/plus.svg") :
            name=="close" ? @image-url("icons/close.svg") :
            name=="search" ? @image-url("icons/search.svg") :
            name=="expand" ? @image-url("icons/expand.svg") :
            name=="list" ? @image-url("icons/list.svg") :
            name=="lyrics" ? @image-url("icons/lyrics.svg") :
            name=="album" ? @image-url("icons/album.svg") :
            name=="settings" ? @image-url("icons/settings.svg") :
        @image-url("icons/music.svg");
}
component Action inherits Rectangle {
    in property<string> title;
    in property<string> icon;
    in property<bool> accent;
    in property<bool> quiet;
    in property<bool> danger;
    in property<length> size:17px;
    in property<bool> clickable:true;
    callback fire();
    width: title=="" ? 36px : 102px; height:36px;
    property<color> ink:accent ? #fff : danger ? #dd2044 : #35353a;
    border-radius:self.height/2;
    opacity:clickable ? 1 : 0.4;
    background:accent ? (area.pressed ? #cb1538 : area.has-hover ? #e51a44 : #f32c52)
             : area.pressed ? #0000001c : area.has-hover ? #0000000f : quiet ? transparent : #eaeaf0a6;
    animate background {duration:115ms;}
    if icon!="":Glyph {
        name:root.icon;ink:root.ink;
        x:root.title=="" ? (parent.width - self.width)/2 : 14px;
        width:root.size*(area.pressed ? 0.86 : 1);
        animate width {duration:120ms;easing:ease-out;}
    }
    if title!="":Label {
        text:root.title;x:root.icon=="" ? 0px : root.size + 8px;
        width:parent.width - self.x;horizontal-alignment:center;
        color:root.ink;font-weight:600;font-size:13px;
    }
    area:=TouchArea { enabled:root.clickable;mouse-cursor:pointer;clicked=>{root.fire();} }
}
component Scrub inherits Rectangle {
    in property<float> ratio;
    in property<bool> volume;
    callback set(float);
    property<float> at:area.pressed ? clamp(area.mouse-x/self.width,0,1) : clamp(ratio,0,1);
    height:22px;
    Rectangle {height:area.has-hover ? 6px : 4px;animate height{duration:130ms;}border-radius:3px;background:#24243520;
        Rectangle {x:0;width:root.at*parent.width;height:parent.height;border-radius:3px;background:area.has-hover ? #f32c52 : #25232caa;}
    }
    Rectangle {x:root.at*parent.width - self.width/2;width:area.has-hover || area.pressed || root.volume ? 12px : 0px;
        height:self.width;border-radius:6px;background:white;drop-shadow-blur:3px;drop-shadow-color:#00000048;drop-shadow-offset-y:1px;
        animate width{duration:110ms;}
    }
    area:=TouchArea {
        mouse-cursor:pointer;
        moved=>{if self.pressed && root.volume{root.set(root.at);}}
        pointer-event(e)=>{ if e.kind==PointerEventKind.up && e.button==PointerEventButton.left{root.set(clamp(self.mouse-x/self.width,0,1));} }
    }
}

export component Player inherits Window {
    title:"Side B";
    icon:@image-url("icons/app.svg");
    background:#fff;preferred-width:1000px;preferred-height:656px;min-width:748px;min-height:535px;
    in property<[Song]> songs;
    in property<[Addon]> addons;
    in property<[Access]> domains;
    in-out property<string> inspector;
    in property<string> inspecting;
    in property<string> folder;
    in property<string> title-text;
    in property<string> artist;
    in property<string> album;
    in property<string> status;
    in property<string> elapsed;
    in property<string> end;
    in property<image> cover;
    in property<color> wash:#f6edf0;
    in property<float> pos;
    in property<float> gain;
    in property<int> current:-1;
    in property<int> count;
    in property<bool> playing;
    in property<bool> scanning;
    in property<bool> installing;
    in property<string> alternative;
    in-out property<bool> manager:false;
    in-out property<string> query;
    property<string> removing;
    property<bool> has-folder:folder!="";
    property<length> pad:clamp(20px,self.width*0.035,46px);
    property<length> left:clamp(282px,self.width*0.36,486px);
    callback act(string,int);
    callback adjust(string,float);
    callback find(string);
    callback manage(string,string);
    in property<bool> manual-path;
    in-out property<bool> entering;
    in-out property<string> path-value;
    callback submit-path(string);
    public function prompt-path(){
        if !root.installing && root.inspector=="" {
            root.path-value="";
            root.entering=true;
        }
    }
    forward-focus:keys;
    keys:=FocusScope{
        key-pressed(e)=>{
            if e.modifiers.control && (e.text=="l" || e.text=="L"){root.prompt-path();return accept;}
            if e.text==Key.Escape && root.inspector!=""{root.inspector="";return accept;}
            if e.text==Key.Escape && root.removing!="" {root.removing="";return accept;}
            if e.text==Key.Escape && root.manager {root.manager=false;return accept;}
            if e.text==" " && !root.manager {root.act("play",0);return accept;}
            if e.text==Key.LeftArrow && !root.manager {root.act("step",-1);return accept;}
            if e.text==Key.RightArrow && !root.manager {root.act("step",1);return accept;}
            return reject;
        }
    }
    if !manager && !has-folder:Rectangle{
        background:@linear-gradient(158deg,#fff 25%,#fdf7f9 68%,#f5f4fb);
        Rectangle{y:parent.height/2 - 150px;height:288px;
            Rectangle{y:4px;width:99px;height:99px;border-radius:25px;background:#fb3c5b;
                drop-shadow-blur:30px;drop-shadow-offset-y:14px;drop-shadow-color:#ef305137;
                Image{width:104px;height:104px;source:@image-url("icons/app.svg");}
            }
            Label{y:125px;height:48px;text:"Side B";font-size:38px;font-weight:800;letter-spacing:-1px;horizontal-alignment:center;}
            Label{y:183px;height:27px;text:"选择音乐文件夹，自动读取里面的歌曲。";color:#73717b;font-size:15px;horizontal-alignment:center;}
            if root.manual-path:Action{y:295px;title:"输入路径";quiet:true;width:98px;fire=>{root.prompt-path();}}
            Action{y:241px;title:"选择音乐文件夹";icon:"folder";width:174px;height:43px;accent:true;fire=>{root.act("choose",0);}}
        }
    }
    if !manager && has-folder:Rectangle {
        Rectangle{x:0;width:root.left;
            background:@linear-gradient(156deg,#f9f9fb,root.wash 66%,#f6f5f8);animate background{duration:580ms;}
            Rectangle{x:parent.width - 1px;width:1px;background:#1513250a;}
            Image{x:24px;y:20px;width:29px;height:29px;source:@image-url("icons/app.svg");}
            Label{x:62px;y:18px;height:33px;text:"Side B";font-size:21px;font-weight:800;letter-spacing:-0.7px;}
            property<length> art-size:clamp(174px,min(self.width - 72px,self.height - 348px),392px);
            Rectangle{
                y:max(67px,(parent.height - self.height)/2 + 12px);
                width:parent.art-size;height:parent.art-size + 214px;
                Rectangle{y:0;width:parent.width;height:self.width;border-radius:13px;
                    background:#efeff2;drop-shadow-color:#20203344;drop-shadow-blur:26px;drop-shadow-offset-y:13px;
                    Rectangle{border-radius:13px;clip:true;
                        if root.cover.width>0:Image{width:100%;height:100%;source:root.cover;image-fit:ImageFit.cover;}
                        if root.cover.width==0:Rectangle{
                            background:@linear-gradient(147deg,#fdfdff,#dddce4);
                            Glyph{name:"music";ink:#b3b2bf;width:34%;}
                        }
                        Rectangle{border-radius:13px;border-width:1px;border-color:#0000000b;}
                    }
                }
                Label{x:0;width:100%;horizontal-alignment:TextHorizontalAlignment.left;y:parent.width + 24px;height:29px;text:root.title-text;font-weight:650;font-size:18px;letter-spacing:-0.35px;}
                Label{x:0;width:100%;horizontal-alignment:TextHorizontalAlignment.left;y:parent.width + 54px;height:22px;text:root.artist;color:#6d6974;font-size:14px;}
                Scrub{y:parent.width + 87px;width:100%;ratio:root.pos;set(v)=>{root.adjust("seek",v);}}
                Label{y:parent.width + 108px;height:16px;width:46%;x:0;text:root.elapsed;color:#767480;font-size:11px;font-weight:600;}
                Label{y:parent.width + 108px;height:16px;width:46%;x:parent.width - self.width;text:root.end;color:#767480;font-size:11px;font-weight:600;horizontal-alignment:right;}
                Rectangle{y:parent.width + 128px;width:192px;height:50px;
                    Action{x:0;icon:"prev";size:21px;quiet:true;clickable:root.count>0;fire=>{keys.focus();root.act("step",-1);}}
                    Action{icon:root.playing ? "pause" : "play";width:49px;height:49px;quiet:true;size:32px;clickable:root.count>0;fire=>{keys.focus();root.act("play",0);}}
                    Action{x:parent.width - self.width;icon:"next";size:21px;quiet:true;clickable:root.count>0;fire=>{keys.focus();root.act("step",1);}}
                }
                Rectangle{y:parent.width + 190px;height:22px;
                    Glyph{x:0;name:"vol";width:16px;ink:#696573;}
                    Scrub{x:25px;width:parent.width - 27px;volume:true;ratio:root.gain;set(v)=>{root.adjust("volume",v);}}
                }
            }
            Rectangle{y:parent.height - 52px;width:root.manual-path ? 222px : 136px;height:36px;
                Action{x:0;width:136px;quiet:true;icon:"folder";title:"更换文件夹";fire=>{root.act("choose",0);}}
                if root.manual-path:Action{x:139px;width:82px;quiet:true;title:"输入路径";fire=>{root.prompt-path();}}
            }
        }
        Rectangle{x:root.left + root.pad;width:parent.width - self.x - root.pad;
            Label{x:0;y:73px;width:parent.width - 54px;height:39px;text:root.folder;font-size:27px;font-weight:700;letter-spacing:-0.6px;}
            Action{x:parent.width - self.width;y:74px;quiet:true;icon:"rescan";size:18px;clickable:!root.scanning;fire=>{root.act("scan",0);}}
            Label{x:1px;y:117px;width:parent.width*0.42;height:28px;text:root.scanning ? "正在读取…" : root.count+" 首歌曲";font-size:13px;color:#87838c;}
            Rectangle{y:114px;x:parent.width - self.width;width:min(parent.width*0.55,226px);height:32px;
                background:#f5f5f7;border-radius:16px;border-width:1px;border-color:search.has-focus ? #f02f54 : transparent;
                Glyph{x:11px;name:"search";width:15px;ink:#87858d;}
                if root.query=="":Label{x:32px;text:"搜索歌曲或艺人";font-size:13px;color:#87858d;}
                search:=TextInput{x:32px;width:parent.width - 59px;height:100%;color:#262528;font-size:13px;vertical-alignment:center;
                    single-line:true;text <=> root.query;edited=>{root.find(self.text);}
                    accepted=>{if root.songs.length>0{root.act("select",root.songs[0].id);}keys.focus();}
                    key-pressed(e)=>{if e.text==Key.Escape{root.query="";root.find("");keys.focus();return accept;}return reject;}
                }
                if root.query!="":Action{x:parent.width - 27px;width:25px;height:25px;icon:"close";size:13px;quiet:true;fire=>{root.query="";root.find("");keys.focus();}}
            }
            Rectangle{y:159px;height:1px;background:#e9e9ed;}
            if root.songs.length>0:ListView{
                y:166px;width:100%;height:parent.height - 196px;
                horizontal-scrollbar-policy:always-off;
                property<int> playing-id:root.query=="" ? root.current : -1;
                changed playing-id=>{
                    if self.playing-id>=0 && self.playing-id<root.songs.length{
                        self.ensure-row-visible(self.playing-id,ScrollBehavior.instant);
                    }
                }
                for song[i] in root.songs:Rectangle{height:60px;
                    property<bool> active:song.id==root.current;
                    Rectangle{x:0;height:56px;border-radius:10px;
                        background:parent.active ? #ffeeF1 : click.has-hover ? #f5f5f7 : transparent;
                        animate background{duration:100ms;}
                        if !parent.active:Label{x:0;width:42px;text:i+1;horizontal-alignment:center;font-size:12px;color:#96949b;}
                        if parent.active:Glyph{x:13px;name:root.playing ? "sound" : "play";width:16px;ink:#ef254c;}
                        Label{x:44px;y:7px;width:parent.width - 109px;height:23px;text:song.name;font-size:15px;font-weight:550;color:song.id==root.current ? #db1c42 : #252328;}
                        Label{x:44px;y:30px;width:parent.width - 109px;height:18px;text:song.author;color:#86838c;font-size:12px;}
                        Label{x:parent.width - 60px;width:47px;text:song.length;font-size:12px;color:#87858f;horizontal-alignment:right;}
                        click:=TouchArea{mouse-cursor:pointer;clicked=>{keys.focus();root.act("select",song.id);}}
                    }
                }
            }
            if root.songs.length==0 && !root.scanning:Rectangle{y:parent.height/2 - 20px;height:95px;
                Glyph{y:0;name:root.query=="" ? "music" : "search";ink:#c7c6cd;width:34px;}
                Label{y:47px;height:24px;text:root.query=="" ? "这个文件夹里没有可播放的歌曲" : "没有匹配的歌曲";horizontal-alignment:center;color:#817f87;}
                if root.query=="":Action{y:82px;title:"管理插件";icon:"plugin";quiet:true;fire=>{root.manager=true;}}
            }
        }
    }

    if !manager:Rectangle {x:parent.width - self.width - root.pad;y:17px;width:root.alternative!="" ? 236px : 96px;height:37px;
        if root.alternative!="":Action{x:0;title:"打开 "+root.alternative;icon:"expand";width:132px;accent:true;fire=>{root.act("open",0);}}
        Action{x:parent.width - self.width;title:"插件";width:94px;icon:"plugin";fire=>{keys.focus();root.manager=true;root.removing="";}}
    }
    if manager:Rectangle{
        background:#f7f7f9;
        property<length> content:min(root.width - 84px,840px);
        Rectangle{width:parent.content;y:27px;height:parent.height - 58px;
            Action{x:0;y:0;width:35px;icon:"back";fire=>{root.manager=false;}}
            Label{x:48px;y:0;width:180px;height:36px;text:"插件";font-size:26px;font-weight:750;}
            if root.manual-path:Action{x:parent.width - 244px;width:91px;y:0;title:"输入路径";quiet:true;clickable:!root.installing;fire=>{root.prompt-path();}}
            Action{x:parent.width - self.width;y:0;width:142px;icon:"plus";title:root.installing ? "正在安装…" : "从文件安装";accent:true;clickable:!root.installing;fire=>{root.manage("install","");}}
            Label{x:1px;y:54px;height:25px;text:"可选择多个 .sbp 文件。安装后手动启用，移除插件会保留歌曲和个人资料。";font-size:13px;color:#76747d;}
            if root.addons.length==0:Rectangle{height:156px;
                Glyph{name:"plugin";width:52px;ink:#bbb9c2;y:2px;}
                Label{y:78px;height:34px;text:"还没有安装插件";font-size:21px;font-weight:650;horizontal-alignment:center;}
                Label{y:121px;height:24px;text:"基础播放器可以直接播放本地音乐。";font-size:14px;horizontal-alignment:center;color:#817f89;}
            }
            if root.addons.length>0:ListView{
                y:95px;height:parent.height - 95px;horizontal-scrollbar-policy:always-off;
                for item in root.addons:Rectangle {height:100px;
                    Rectangle{height:91px;background:white;border-radius:16px;border-width:1px;border-color:#eae9ee;
                        Rectangle{x:17px;width:42px;height:42px;border-radius:11px;background:item.active ? #ffedf1 : #f2f2f5;
                            Glyph{width:23px;name:item.kind=="decoder" ? "sound" : item.kind=="frontend" ? "album" : item.kind=="lyrics" ? "lyrics" : item.kind=="translation" ? "list" : item.kind=="effects" ? "settings" : "plugin";ink:item.active ? #ec3156 : #85828b;}
                        }
                        Rectangle{x:74px;width:parent.width - (item.network ? 334px : 266px);height:65px;
                            Label{x:0;width:100%;y:0;height:25px;text:item.title+"   "+item.version;font-weight:680;font-size:15px;}
                            Label{x:0;width:100%;y:27px;height:38px;vertical-alignment:top;text:item.problem!="" ? item.problem : item.detail;font-size:13px;wrap:word-wrap;color:item.problem!="" ? #cb4a2d : #74727d;}
                        }
                        if item.network:Action{x:parent.width - 245px;width:64px;quiet:true;title:"权限";clickable:!root.installing;fire=>{root.manage("domains",item.id);}}
                        Action{x:parent.width - 176px;width:75px;clickable:!root.installing;accent:!item.enabled;
                            title:root.removing==item.id ? "取消" : item.enabled ? "停用" : "启用";
                            fire=>{if root.removing==item.id{root.removing="";}else{root.manage(item.enabled ? "off" : "on",item.id);}}
                        }
                        Action{x:parent.width - 95px;width:83px;danger:true;quiet:true;clickable:!root.installing;title:root.removing==item.id ? "确认移除" : "移除";
                            fire=>{if root.removing==item.id{root.removing="";root.manage("remove",item.id);}else{root.removing=item.id;}}
                        }
                    }
                }
            }
        }
    }
    if inspector!="":Rectangle{
        background:#16111d58;
        TouchArea{clicked=>{root.inspector="";}}
        Rectangle{width:484px;height:min(184px + root.domains.length*55px,root.height - 72px);
            background:#fafafd;border-radius:24px;drop-shadow-color:#18132233;drop-shadow-blur:34px;drop-shadow-offset-y:18px;
            TouchArea{}
            Label{x:26px;y:19px;width:parent.width - 97px;height:36px;text:root.inspecting;font-size:20px;font-weight:700;}
            Action{x:parent.width - 55px;y:18px;icon:"close";width:32px;height:32px;size:14px;fire=>{root.inspector="";}}
            Label{x:26px;y:62px;width:parent.width - 52px;height:60px;text:"手动运行时，插件可向允许的域名发送所选歌曲的标题、艺人、专辑、时长和均衡器参数。只授权你信任的插件。";wrap:word-wrap;color:#77747d;font-size:13px;}
            ScrollView{x:25px;y:133px;width:parent.width - 50px;height:parent.height - 166px;content-height:55px*root.domains.length;horizontal-scrollbar-policy:always-off;
                for d[i] in root.domains:Rectangle{x:0;y:i*55px;height:53px;width:parent.width - 8px;
                    Rectangle{width:100%;height:1px;y:0px;background:#e8e7eb;}
                    Label{x:1px;width:parent.width - 110px;text:d.host;font-weight:550;}
                    Action{x:parent.width - 92px;width:90px;title:d.granted ? "撤销允许" : "允许访问";danger:d.granted;clickable:!root.installing;
                        fire=>{root.manage(d.granted ? "revoke" : "grant",d.host);}}
                }
            }
        }
    }
    if entering:Rectangle{
        background:#16111d58;
        TouchArea{clicked=>{root.entering=false;keys.focus();}}
        Rectangle{width:492px;height:190px;background:#fafafd;border-radius:24px;drop-shadow-color:#18132233;drop-shadow-blur:34px;drop-shadow-offset-y:18px;
            TouchArea{}
            Label{x:24px;y:18px;height:35px;text:root.manager ? "输入插件包路径" : "输入音乐文件夹路径";font-size:19px;font-weight:700;}
            Rectangle{y:65px;width:parent.width - 48px;height:43px;border-radius:12px;background:white;border-width:1px;border-color:field.has-focus ? #f02f54 : #dddde3;
                if root.path-value=="":Label{x:12px;color:#918d97;text:root.manager ? ".sbp 文件的完整路径" : "音乐文件夹的完整路径";}
                field:=TextInput{x:12px;width:parent.width - 24px;height:100%;single-line:true;vertical-alignment:center;font-size:14px;color:#262528;
                    text <=> root.path-value;
                    accepted=>{root.submit-path(self.text);}
                    key-pressed(e)=>{if e.text==Key.Escape{root.entering=false;keys.focus();return accept;}return reject;}
                }
                init=>{field.focus();}
            }
            Action{x:parent.width - 212px;y:128px;width:88px;title:"取消";fire=>{root.entering=false;keys.focus();}}
            Action{x:parent.width - 112px;y:128px;width:88px;accent:true;clickable:root.path-value!="";title:root.manager ? "安装" : "打开";fire=>{root.submit-path(root.path-value);}}
        }
    }
    if status!="":Rectangle{
        y:parent.height - 57px;width:min(parent.width - 48px,msg.preferred-width + 76px);height:43px;border-radius:22px;background:#22212bf2;
        drop-shadow-blur:14px;drop-shadow-color:#00000020;
        msg:=Label{x:21px;width:parent.width - 64px;text:root.status;color:#fff;font-size:13px;}
        Glyph{x:parent.width - 30px;name:"close";ink:white;width:14px;}
        TouchArea{mouse-cursor:pointer;clicked=>{root.act("dismiss",0);}}
    }
}
}
