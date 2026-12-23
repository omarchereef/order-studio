//! Demo data, to explore Order Studio with something in it. Only fills an empty database.
use chrono::{Duration, Utc};
use serde_json::Value;

use super::{clients, money, projects, tasks};
use crate::db::Db;
use crate::fail::Res;
use crate::row;

pub fn run(db: &Db) -> Res<bool> {
    if db.count("SELECT COUNT(*) FROM clients", &[])? > 0 {
        return Ok(false);
    }
    let day = |n: i64| Value::from((Utc::now() + Duration::days(n)).format("%Y-%m-%d").to_string());
    for (name, company, email, phone, address, website, instagram) in [
        ("Lina Haddad", "Lumina Creative Lab", "lina@lumina.studio", "+971 50 111 2233", "Dubai, UAE", "https://lumina.studio", "https://instagram.com/lumina"),
        ("Karim Ben Salah", "Kinetic Co.", "karim@kinetic.co", "+216 20 456 789", "Tunis, Tunisia", "https://kinetic.co", ""),
        ("Sofia Marchetti", "Stellar Fintech", "sofia@stellar.io", "+33 6 12 34 56 78", "Paris, France", "https://stellar.io", ""),
        ("Yousef Al-Qahtani", "The Coffee Club", "yousef@coffeeclub.sa", "+966 55 987 6543", "Riyadh, KSA", "", "https://instagram.com/coffeeclub"),
        ("Maya Trabelsi", "", "maya@mail.com", "", "Sousse, Tunisia", "", ""),
    ] {
        clients::create(db, &row! { "full_name": name, "company_name": company, "email": email, "phone": phone, "address": address, "website": website, "instagram": instagram })?;
    }
    for (client, title, description, kind, price, start, deadline, priority) in [
        (1, "Lumina Brand Identity", "Complete visual overhaul for a wellness startup: logo, palette, guidelines.", "Graphic Design", 2400, Some(-20), Some(3), "High"),
        (1, "Lumina Launch Reel", "30s motion reel for the product launch on Instagram & TikTok.", "Motion Design", 1200, Some(-5), Some(9), "Medium"),
        (2, "Kinetic Explainer Video", "60s 2D explainer about the platform onboarding.", "Motion Design", 1800, Some(-30), Some(-2), "High"),
        (3, "Stellar App Prototype", "Fintech onboarding flow and dashboard screens.", "UI/UX Design", 3200, Some(-12), Some(15), "Medium"),
        (4, "Coffee Club Spec Ad", "AI-generated 15s commercial, photoreal.", "AI Video Generation", 900, Some(-40), Some(-10), "Low"),
        (2, "Kinetic Social Pack", "Monthly social media templates.", "Social Media Management", 600, None, None, "Low"),
    ] {
        projects::create(db, &row! { "client_id": client, "title": title, "description": description, "type": kind, "price": price, "start_date": start.map(day), "deadline": deadline.map(day), "priority": priority })?;
    }
    for (project, title, due, priority, done) in [
        (1, "Moodboard & references", -15, "Medium", 1),
        (1, "Logo exploration — 3 routes", -6, "High", 1),
        (1, "Final logo refinement", 1, "High", 0),
        (1, "Brand guidelines PDF", 3, "Medium", 0),
        (2, "Storyboard", 2, "High", 0),
        (2, "Animate scenes 1–4", 6, "Medium", 0),
        (3, "Voice-over recording", -8, "Medium", 1),
        (3, "Final render & delivery", -3, "High", 1),
        (4, "Onboarding wireframes", -4, "Medium", 1),
        (4, "High-fidelity screens", 0, "High", 0),
        (4, "Clickable prototype", 12, "Low", 0),
        (5, "Generate shots", -14, "Medium", 1),
    ] {
        tasks::create(db, &row! { "project_id": project, "title": title, "due_date": day(due), "priority": priority, "completed": done })?;
    }
    for (project, amount, status, date, notes) in [
        (1, 1200, "Received", -18, "50% deposit"),
        (3, 1800, "Received", -1, "Full payment"),
        (4, 1600, "Received", -10, "Milestone 1"),
        (4, 1600, "Pending", 15, "Milestone 2"),
        (5, 900, "Received", -40, "Paid upfront"),
        (2, 600, "Overdue", -3, "Deposit"),
        (1, 1200, "Pending", 3, "Final 50%"),
        (3, 700, "Received", -70, "Storyboard phase"),
        (5, 400, "Received", -100, "Previous spec ad"),
    ] {
        money::create(db, &row! { "project_id": project, "amount": amount, "status": status, "payment_date": day(date), "notes": notes })?;
    }
    Ok(true)
}
