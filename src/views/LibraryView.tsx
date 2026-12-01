// Bibliothèque : historique complet des captures (jalon SP3).
export default function LibraryView() {
  return (
    <div className="mx-auto max-w-2xl">
      <h1 className="text-xl font-bold">Bibliothèque</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Historique, recherche et favoris
      </p>

      <div className="mt-6 flex flex-col items-center gap-3 rounded-[14px] border border-dashed border-white/12 bg-white/[0.02] p-10 text-center">
        <svg
          viewBox="0 0 24 24"
          className="h-9 w-9 text-muted"
          fill="none"
          stroke="currentColor"
          strokeWidth={1.4}
        >
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M3 9h18" />
        </svg>
        <p className="text-[13px] font-semibold">Bientôt disponible</p>
        <p className="max-w-sm text-[12px] text-muted">
          La bibliothèque complète (recherche, favoris, filtres) arrive dans un
          prochain jalon. En attendant, retrouve tes captures récentes sur
          l'Accueil ou dans ton dossier d'enregistrement.
        </p>
      </div>
    </div>
  );
}
