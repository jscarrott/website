---
title: Senior Rust Software Engineer & Platform Lead
org: RazorSecure
location: Remote
date: December 2019 – Present
emoji: "🚀"
accent: yellow
---
- **Platform architecture and leadership** I own the technical roadmap for the on-train detection agent and coordinate architectural decisions across embedded software, backend services and the web application. That includes planning how to deliver updates to trains on isolated networks.
- **Incremental migration from Python to Rust** I led the migration of our intrusion detection agent from Python to Rust. We replaced components in stages so the agent could stay in service throughout the transition.
- **Fault-tolerant agent architecture** I designed the agent so that a failed monitor can restart independently while the others continue inspecting traffic.
- **High-performance packet inspection** I designed and built packet inspection software in Rust for railway equipment with limited processing power and memory. I also developed a firewall for an embedded rail security gateway.
- **Cloud and on-site deployment** I brought our services into a common release process for cloud, on-site and air-gapped installations. Automating releases gave the team a consistent way to deploy the platform across those environments.
- **Database performance** I led changes to how we store and process alerts. Improving indexing and batch processing allowed large jobs to complete without running out of memory.
- **Railway simulation and automated testing** To test the agent under realistic operating conditions, I built tools that generate network traffic and GPS readings along real rail routes. Our continuous integration tests exercise the messaging path through a live MQTT broker.
- **Requirements traceability and test evidence** I built the Rust and React platform that RazorSecure uses for all manual testing. Teams can trace requirements to versioned test plans, capture evidence, sign off results and generate PDF reports.

## CV
- **Technical leadership** Own the technical roadmap for the on-train detection agent. Coordinate architecture across embedded software, backend services and the web application, including support for offline updates.
- **Rust migration** Led the incremental migration of a production railway intrusion detection agent from Python to Rust, keeping the system operational throughout the transition.
- **Fault isolation** Designed a recovery mechanism that restarts failed monitors independently so the rest of the agent continues processing traffic.
- **Packet inspection** Designed and built high-performance packet inspection software in Rust for resource-constrained railway equipment. Developed a firewall for an embedded rail security gateway.
- **Release engineering** Standardised deployment across cloud, on-site and air-gapped environments. Automated the release process for distributed services.
- **Database performance** Resolved memory failures in large alert-processing jobs by improving database indexing and batch processing.
- **Test infrastructure** Built the Rust and React platform used for all manual testing, from requirements tracking to evidence capture and sign-off. Developed rail traffic generators and automated integration tests using MQTT.
