<?php
/**
 * Plugin Name: Notiflag no language cookie
 * Description: Polylang setzt kein Cookie pll_language mehr, damit der SiteGround-Seitencache greift.
 *
 * Die Sprache steht in der URL (DE ohne Präfix, EN unter /en/), das Cookie ist dafür nicht nötig.
 * Solange es gesetzt wird, cacht SiteGround keine Seite (x-proxy-cache-info: SKIP_CACHE_SET_COOKIE).
 * mu-plugins laden vor Polylang, daher greift die Konstante hier wie in wp-config.php.
 */
if (!defined('PLL_COOKIE')) {
    define('PLL_COOKIE', false);
}
