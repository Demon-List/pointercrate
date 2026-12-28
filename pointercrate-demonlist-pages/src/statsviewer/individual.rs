use crate::statsviewer::stats_viewer_html;
use maud::{html, Markup};
use pointercrate_core::localization::tr;
use pointercrate_core_pages::{head::HeadLike, trp_html, PageFragment};
use pointercrate_demonlist::{list::List, nationality::Nationality};

#[derive(Debug)]
pub struct IndividualStatsViewer {
    pub nationalities_in_use: Vec<Nationality>,
    pub list: List,
}

impl From<IndividualStatsViewer> for PageFragment {
    fn from(stats_viewer: IndividualStatsViewer) -> Self {
        PageFragment::new(
            "Individual Stats Viewer",
            "The pointercrate individual stats viewer, a ranking of the worlds best Geometry Dash players. Now more local than ever, \
             allowing you to see who's the best in your state!",
        )
        .module("/static/demonlist/js/modules/statsviewer.js")
        .module("/static/demonlist/js/statsviewer/individual.js")
        .stylesheet("/static/demonlist/css/statsviewer.css")
        .stylesheet("/static/core/css/sidebar.css")
        .body(stats_viewer.body())
    }
}

impl IndividualStatsViewer {
    fn body(&self) -> Markup {
        html! {
            nav.flex.wrap.m-center.fade #statsviewers style="text-align: center; z-index: 1" {
                a.button.white.hover.no-shadow href=(format!("/{}/statsviewer/", &self.list.as_str())){
                    b {(tr("statsviewer-individual"))}
                }
                a.button.white.hover.no-shadow href=(format!("/{}/statsviewer/nations/", &self.list.as_str())) {
                    b {(tr("statsviewer-nation"))}
                }
            }
            (super::world_map())
            div.flex.m-center.container {
                main.left {
                    section.panel.fade.closable #time-machine style="display:none" {
                        span.plus.cross.hover {}
                        form #time-machine-form novalidate = "" {
                            div.underlined {
                                h2 { (tr("time-machine")) }
                            }
                            p {
                                (tr("time-machine.statsviewer-info"))
                            }
                            div.flex.col {
                                span.form-input #time-machine-destination data-type = "datetime-local" {
                                    h3 { (tr("time-machine.destination-field")) }
                                    input name="time-machine-destination" type="datetime-local" min="2017-08-04T00:00" required;
                                    p.error {}
                                }

                                div.cb-container.flex.no-stretch style="margin-bottom:10px; text-align: start;" {
                                    i {(tr("time-machine.show-banned-field"))}
                                    input #show-banned-checkbox type = "checkbox";
                                    span.checkmark {}
                                }
                            }
                            input.button.blue.hover type = "submit" style = "margin: 15px auto 0px;" value=(tr("time-machine.submit"));
                        }
                    }

                    div.panel.fade.blue.flex.space #active-time-machine style="align-items: center; display: none;" {
                        span style = "text-align: center"{
                            (tr("time-machine.active-statsviewer-info"))
                            br;
                            b #active-time-machine-datetime {
                                "67-67-67"
                            }
                        }
                        a.white.button #active-time-machine-return style = "margin-left: 15px"{ b{ (tr("time-machine.return")) }}
                    }

                    (stats_viewer_html(Some(&self.nationalities_in_use), super::standard_stats_viewer_rows(&self.list), false))
                }
                aside.right {
                    section #submit.panel.fade.js-scroll-anim data-anim = "fade" {
                        h3.underlined {
                            (tr("time-machine"))
                        }
                        p { (tr("time-machine.statsviewer-panel-info")) }
                        a.blue.hover.button.js-scroll data-destination = "time-machine" data-reveal = "true" {
                            (tr("time-machine.statsviewer-open"))
                        }
                    }
                    (super::demon_sorting_panel())
                    (super::continent_panel())
                    (super::hide_subdivision_panel())
                    section.panel.fade style = "overflow: initial;" {
                        h3.underlined {
                            (tr("subdivision-panel"))
                        }
                        p {
                            (trp_html!(
                                "subdivision-panel.info",
                                "countries" =
                                html! {
                                    span.tooltip {
                                        (tr("subdivision-panel.info-countries"))

                                        span.tooltiptext.fade {
                                            r#"Argentina, Australia, Brazil, Canada, Chile, Colombia, Finland, France, Germany, Italy, Mexico, Netherlands, Norway, Peru, Poland, Russian Federation, South Korea, Spain, Ukraine, United Kingdom, United States"#
                                        }
                                    }
                                }
                            ))
                        }
                        div.dropdown-menu.js-search #subdivision-dropdown data-default = "None" {
                            div{
                                input type="text" style = "cfont-weight: bold;";
                            }
                            div.menu {
                                ul {
                                    li.white.hover.underlined data-value = "None" {(tr("subdivision-panel.option-none"))}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
