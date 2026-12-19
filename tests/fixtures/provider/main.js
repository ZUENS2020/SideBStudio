// Development fixture. Only resolve returns an audio URL. No cloud writes.
const {op, target, account, offset = 0} = input;
const entry = (key, title, options = {}) => ({key, title, type:"folder", ...options});
if (op === "account") return {
    account:target || "demo", title:"公开音频测试", storage:true,
    qualities:[{id:"auto",title:"自动"},{id:"original",title:"原始"}]
};
if (op === "favorites") return {liked:["1"]};
if (op === "resolve") {
    const clip = Number(target) % 2 === 0 ? "audio-analyser/viper.mp3" : "audio-basics/outfoxing.mp3";
    const url = "https://mdn.github.io/webaudio-examples/" + clip;
    return {stream:input.features?.includes("stream.headers") ? {url,headers:{Accept:"audio/mpeg"}} : url};
}
if (op !== "list") return {applied:target === "ok"};
if (target === "missing-grant") return {http:{domain:"mdn.github.io",path:"/"}};
if (target === "save") return {rows:[],store:{last:"saved"}};
if (account !== "demo") return {rows:[{title:account}],saved:input.storage.last,chosen:input.quality};
if (target === "root") {
    if (offset === 0) return {rows:[
        entry("fav","我喜欢的音乐",{icon:"heart"}),
        entry("daily","每日推荐",{icon:"star"})
    ],nextCursor:"folders"};
    if (input.cursor !== "folders") return {error:"Missing root cursor"};
    return {rows:[
        entry("own","创建的歌单",{section:true}),
        entry("saved","收藏的歌单",{section:true})
    ]};
}
if (target === "own" || target === "saved") {
    const names = target === "own" ? ["午后","城市漫步","夜间电台"] : ["电影配乐","游戏原声"];
    return {rows:names.map(title => entry(title,title,{type:"playlist"}))};
}
if (offset && input.cursor !== "page-"+offset) return {error:"Missing page cursor"};
const rows = [];
for (let i=offset+1; i<=Math.min(33,offset+15); ++i) {
    rows.push(entry(String(i),i%2 === 0 ? "Viper" : "Outfoxing",{
        seconds:60,type:"track",detail:"测试艺人",album:"演示专辑",actions:["favorite"]
    }));
}
return {nextCursor:offset+15<33 ? "page-"+(offset+15) : null,rows};
