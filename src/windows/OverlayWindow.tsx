// Fenêtre `overlay` : aiguille vers le sélecteur adapté au mode courant.
//
// Le backend décide du mode : `region_info` renvoie les infos de l'écran gelé
// quand on est en **zone**, et `null` en **fenêtre** (jalon F).
import { useEffect, useState } from "react";
import { regionInfo, type RegionInfo } from "../lib/tauri";
import RegionPicker from "./RegionPicker";
import WindowPicker from "./WindowPicker";

export default function OverlayWindow() {
  const [info, setInfo] = useState<RegionInfo | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    regionInfo()
      .then((i) => setInfo(i))
      .catch(() => setInfo(null))
      .finally(() => setReady(true));
  }, []);

  if (!ready) return null;
  return info ? <RegionPicker info={info} /> : <WindowPicker />;
}
