/**
 * Exécute une promesse « feu-et-oublie ».
 *
 * Ces appels (fermeture d'une fenêtre, annulation d'une sélection…) n'ont pas
 * de valeur de retour à traiter et surviennent souvent juste avant qu'une
 * fenêtre ne disparaisse : un échec n'est donc pas actionnable. On absorbe le
 * rejet pour éviter un `unhandledrejection`, tout en gardant l'intention
 * explicite « on ne l'attend pas ».
 */
export function fireAndForget(promise: Promise<unknown>): void {
  void promise.catch(() => {});
}
