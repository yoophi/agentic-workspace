import {useState} from "react";
import {ModelSelector} from "@/features/chat/model-selector";
export default {title:"Molecules/aw-mini/Model selector",component:ModelSelector};
export function SelectModel(){
  const [value,setValue]=useState("default");
  return <ModelSelector label="모델" value={value} onChange={setValue} disabled={false} options={[{id:"default",label:"기본 모델"},{id:"wide",label:"Long model name with extended context"}]}/>;
}
