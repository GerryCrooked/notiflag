<?php
/**
 * Plugin Name: Notiflag hreflang x-default
 * Description: Setzt hreflang="x-default" auf die englische Version (Polylang).
 */
add_filter('pll_rel_hreflang_attributes', function ($hreflangs) {
    if (isset($hreflangs['en']) && !isset($hreflangs['x-default'])) {
        $hreflangs['x-default'] = $hreflangs['en'];
    }
    return $hreflangs;
});
