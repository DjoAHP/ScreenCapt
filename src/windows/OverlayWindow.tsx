// Fenêtre `overlay` : aiguille vers le sélecteur adapté au mode courant.
//
// Le backend décide du mode : `region_info` renvoie les infos de l'écran gelé
// quand on est en **zone**, et `null` en **fenêtre** (jalon F).
//
// IMPORTANT : la fenêtre `overlay` est **préchargée** au démarrage (cachée).
// Son composant se monte une fois, au lancement. Il faut donc **relire le mode
// à chaque ouverture**, via l'événement `overlay-opened` émis par le backend ;
// sinon le mode resterait figé sur celui du tout premier montage.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { regionInfo, type RegionInfo } from "../lib/tauri";
import { fireAndForget } from "../lib/async";
import RegionPicker from "./RegionPicker";
import WindowPicker from "./WindowPicker";

export default function OverlayWindow() {
  const [info, setInfo] = useState<RegionInfo | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    const refresh = () => {
      regionInfo()
        .then((i) => setInfo(i))
        .catch(() => setInfo(null))
        .finally(() => setReady(true));
    };

    refresh();
    const unlisten = listen("overlay-opened", refresh);
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  if (!ready) return null;
  return info ? <RegionPicker info={info} /> : <WindowPicker />;
}
