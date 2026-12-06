<?php
/**
 * Plugin Name: Notiflag no Bunny fonts
 * Description: Entfernt die Brizy-Einbindung von fonts.bunny.net (Stylesheet und preconnect) aus dem Frontend.
 *
 * Brizy lädt für seine globalen Typografie-Vorgaben die Schrift Overpass in 18 Schnitten und 15 Zeichensätzen
 * (render-blocking, ca. 38 KB CSS plus Verbindung zu einem Drittanbieter). Die Startseiten bestehen nur aus
 * Embed-Code-Blöcken mit eigenen, lokal gehosteten Schriften (Archivo, IBM Plex Sans/Mono); Overpass wird
 * nirgends angezeigt. Die Datenschutzerklärung sagt „Schriften lokal“ – ohne dieses Modul stimmt das nicht.
 *
 * Im Brizy-Editor bleibt alles unverändert. Entfernen dieser Datei stellt den alten Zustand her.
 */
if (!defined('ABSPATH')) {
    exit;
}

add_action('template_redirect', function () {
    if (is_admin() || wp_doing_ajax() || is_feed() || is_customize_preview()
        || isset($_GET['brizy-edit']) || isset($_GET['brizy-edit-iframe'])
        || (defined('REST_REQUEST') && REST_REQUEST)) {
        return;
    }
    ob_start(function ($html) {
        if (!is_string($html) || strpos($html, 'fonts.bunny.net') === false) {
            return $html;
        }
        $clean = preg_replace('#<link\b[^>]*fonts\.bunny\.net[^>]*>\s*#i', '', $html);
        return is_string($clean) ? $clean : $html;
    });
});
