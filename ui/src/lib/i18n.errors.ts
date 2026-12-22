export const enErrors = {
  errorProtocol: 'The server sent an invalid message.',
  errorIo: 'A file or connection could not be read or written.',
  errorDatabase: 'The local database could not be accessed.',
  errorMigration: 'The local database could not be upgraded.',
  errorJson: 'The data could not be read.',
  errorTimeout: 'The request timed out. Try again.',
  errorLoginRejected: 'The server rejected your login. Check your username and password.',
  errorLoginInvalidUsername:
    'The server rejected this username. Use only printable ASCII characters, no leading or trailing spaces, and at most 30 characters.',
  errorLoginEmptyPassword: 'Enter your password to log in.',
  errorLoginInvalidPass:
    'The password was rejected for this username. Check your password and caps lock.',
  errorLoginInvalidVersion:
    'The server rejected this client version. Please report an issue.',
  errorLoginServerFull: 'The server is full. Try again later.',
  errorLoginServerPrivate:
    'This server is not accepting new registrations or connections right now.',
  errorServerClosed: 'The server closed the connection.',
  errorConnectionClosed: 'The connection closed unexpectedly.',
  errorUnexpectedServer: 'The server sent an unexpected response.',
  errorLoggedInElsewhere: 'This account is already logged in elsewhere.',
  errorChannelClosed: 'An internal task stopped unexpectedly.',
  errorNotConnected: 'Connect to the network first.',
  errorInvalidInput: 'Some entered values are not valid.',
  errorTransfer: 'The transfer could not be completed.',
  errorNotFound: 'The requested item could not be found.',
  errorJoin: 'A background task failed to finish.',
  errorAudio: 'The audio file could not be processed.',
  errorNetwork: 'The online service could not be reached.',
  errorCache: 'The local cache could not be accessed.',
  errorUnsupported: 'This provider or item is not supported.',
  errorOpenExternal: 'The link could not be opened.',
  errorLogExport: 'Logs could not be exported.',
  errorUnknown: 'Unexpected error ({code}).',
  errorUnexpected: 'Unexpected error.',
  errorBackend: 'The background service reported an error.',
} as const;

export type ErrorTranslationKey = keyof typeof enErrors;

export const frErrors: Record<ErrorTranslationKey, string> = {
  errorProtocol: 'Le serveur a envoyé un message invalide.',
  errorIo: 'Un fichier ou une connexion n’a pas pu être lu ou écrit.',
  errorDatabase: 'La base de données locale est inaccessible.',
  errorMigration: 'La base de données locale n’a pas pu être mise à niveau.',
  errorJson: 'Les données n’ont pas pu être lues.',
  errorTimeout: 'La requête a expiré. Réessayez.',
  errorLoginRejected: 'Le serveur a refusé la connexion. Vérifiez le nom d’utilisateur et le mot de passe.',
  errorLoginInvalidUsername:
    'Le serveur a refusé ce nom d’utilisateur. Utilisez uniquement des caractères ASCII imprimables, sans espace au début ni à la fin, et au plus 30 caractères.',
  errorLoginEmptyPassword: 'Saisissez votre mot de passe pour vous connecter.',
  errorLoginInvalidPass:
    'Le mot de passe a été refusé pour ce nom d’utilisateur. Vérifiez votre mot de passe et la touche Verr. Maj.',
  errorLoginInvalidVersion:
    'Le serveur a refusé la version de ce client. Veuillez signaler un problème.',
  errorLoginServerFull: 'Le serveur est complet. Réessayez plus tard.',
  errorLoginServerPrivate:
    'Ce serveur n’accepte pas de nouvelles inscriptions ni de nouvelles connexions pour le moment.',
  errorServerClosed: 'Le serveur a fermé la connexion.',
  errorConnectionClosed: 'La connexion s’est fermée de manière inattendue.',
  errorUnexpectedServer: 'Le serveur a envoyé une réponse inattendue.',
  errorLoggedInElsewhere: 'Ce compte est déjà connecté ailleurs.',
  errorChannelClosed: 'Une tâche interne s’est arrêtée de manière inattendue.',
  errorNotConnected: 'Connectez-vous d’abord au réseau.',
  errorInvalidInput: 'Certaines valeurs saisies ne sont pas valides.',
  errorTransfer: 'Le transfert n’a pas pu être terminé.',
  errorNotFound: 'L’élément demandé est introuvable.',
  errorJoin: 'Une tâche d’arrière-plan n’a pas pu se terminer.',
  errorAudio: 'Le fichier audio n’a pas pu être traité.',
  errorNetwork: 'Le service en ligne est injoignable.',
  errorCache: 'Le cache local est inaccessible.',
  errorUnsupported: 'Ce fournisseur ou cet élément n’est pas pris en charge.',
  errorOpenExternal: 'Le lien n’a pas pu être ouvert.',
  errorLogExport: 'Les journaux n’ont pas pu être exportés.',
  errorUnknown: 'Erreur inattendue ({code}).',
  errorUnexpected: 'Erreur inattendue.',
  errorBackend: 'Le service d’arrière-plan a signalé une erreur.',
};
