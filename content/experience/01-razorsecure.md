---
title: Senior Rust Software Engineer & Platform Lead
org: RazorSecure
location: Remote
date: December 2019 – Present
emoji: "🚀"
accent: yellow
---
- **Platform architecture and leadership** I lead the technical roadmap for a small engineering team at RazorSecure. My remit spans the on-train detection agent, backend services and web application. Recent design decisions include how to distribute configuration changes and deploy updates on networks isolated from the internet.
- **Incremental migration from Python to Rust** I led the rewrite of our intrusion detection agent, replacing one component per sprint while keeping the rest of the system operational. The Rust agent now runs on more than 1,000 trains.
- **Fault-tolerant agent architecture** A failed monitor can interrupt detection across a train. I designed a supervised Tokio runtime that restarts individual monitors while the others continue processing traffic. We also replaced dependencies on C libraries with native Rust implementations.
- **High-performance packet inspection** My zero-copy Rust library sustained more than one million packets per second with sub-microsecond latency using eBPF and XDP. I also developed an L2–L7 firewall for an embedded railway security gateway.
- **Cloud and on-site deployment** Consolidating around 18 services into a single Helm chart gave us a common deployment process for Azure and customer-managed Kubernetes clusters, including air-gapped installations. I also moved continuous integration to GitHub Actions and automated releases.
- **Database performance** Large alert batches were exhausting memory. I led the PostgreSQL changes that eliminated these failures, using functional indexes, partition pruning and bulk inserts.
- **Railway simulation and automated testing** To test the agent under realistic operating conditions, I built tools that generate network traffic and GPS readings along real rail routes. Our continuous integration tests exercise the messaging path through a live MQTT broker.
- **Requirements traceability and test evidence** I built the Rust and React platform that RazorSecure uses for all manual testing. Teams can trace requirements to versioned test plans, capture evidence, sign off results and generate PDF reports.

## CV
- **Technical leadership** Own the roadmap for a small engineering team across the on-train agent, backend services and web application. Designed configuration distribution and offline updates for isolated rail networks.
- **Rust migration** Led the incremental rewrite of the intrusion detection agent from Python to Rust. Replaced one component per sprint while keeping the system operational. The Rust agent now runs on more than 1,000 trains.
- **Fault isolation** Designed a supervised Tokio runtime that restarts failed monitors independently so other monitors continue processing traffic.
- **Packet inspection** Built a zero-copy Rust library that sustained over one million packets per second with sub-microsecond latency using eBPF and XDP. Developed an L2–L7 firewall for an embedded rail gateway.
- **Release engineering** Consolidated around 18 services into one Helm chart for Azure, on-premises and air-gapped Kubernetes deployments. Automated releases with GitHub Actions.
- **Database performance** Eliminated memory failures in PostgreSQL batch jobs through functional indexes, partition pruning and bulk inserts.
- **Test infrastructure** Built the Rust and React platform used for all manual testing, from requirements tracking to evidence capture and sign-off. Developed rail traffic generators and automated integration tests using MQTT.
